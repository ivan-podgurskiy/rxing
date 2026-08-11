use crate::decode;
use crate::error::NativeError;
use crate::options::NativeOptions;
use image::DynamicImage;
use rxing::{BarcodeFormat, Point, RXingResult, point};
use std::collections::{HashSet, VecDeque};

const MIN_REGION_MARGIN: u32 = 100;
const MAX_DEPTH: u8 = 4;
const POINT_EPSILON: f32 = 1.0;
// One-dimensional readers report the same bar span on whichever scan row succeeded.
const ONE_D_SCANLINE_TOLERANCE_RATIO: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Region {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
    depth: u8,
}

impl Region {
    pub(crate) fn root(width: u32, height: u32) -> Self {
        Self {
            left: 0,
            top: 0,
            width,
            height,
            depth: 0,
        }
    }
}

pub(crate) trait RegionDecoder {
    fn decode(&mut self, region: Region) -> Result<Option<RXingResult>, NativeError>;

    fn equivalent(&self, left: &RXingResult, right: &RXingResult) -> bool {
        equivalent_results(left, right)
    }
}

pub(crate) fn scan_regions<D: RegionDecoder>(
    root: Region,
    max_results: usize,
    decoder: &mut D,
) -> Result<Vec<RXingResult>, NativeError> {
    let mut pending = VecDeque::from([root]);
    let mut scheduled = HashSet::from([root]);
    let mut results = Vec::new();

    while !pending.is_empty() {
        if results.len() >= max_results {
            break;
        }

        let Some(region) = pending.pop_front() else {
            break;
        };
        let Some(result) = decoder.decode(region)? else {
            if region.depth == 0 {
                for seed in seed_regions(region)? {
                    if results.len() >= max_results {
                        break;
                    }

                    if scheduled.insert(seed) {
                        pending.push_back(seed);
                    }
                }
            }

            continue;
        };

        let local_points = result.getPoints().to_vec();
        let translated = translate_result(result, region.left, region.top)?;

        let duplicate = results
            .iter()
            .any(|existing| decoder.equivalent(existing, &translated));

        if !duplicate {
            results.push(translated);
        }

        if results.len() >= max_results {
            continue;
        }

        for child in child_regions(region, &local_points)? {
            if results.len() >= max_results {
                break;
            }

            if scheduled.insert(child) {
                pending.push_back(child);
            }
        }
    }

    Ok(results)
}

fn seed_regions(root: Region) -> Result<Vec<Region>, NativeError> {
    let half_width = root.width / 2;
    let half_height = root.height / 2;

    if half_width == 0 || half_height == 0 {
        return Ok(Vec::new());
    }

    let right = root
        .left
        .checked_add(half_width)
        .ok_or(NativeError::InternalError)?;
    let bottom = root
        .top
        .checked_add(half_height)
        .ok_or(NativeError::InternalError)?;
    let center_left = root
        .left
        .checked_add(half_width / 2)
        .ok_or(NativeError::InternalError)?;
    let center_top = root
        .top
        .checked_add(half_height / 2)
        .ok_or(NativeError::InternalError)?;
    let depth = root
        .depth
        .checked_add(1)
        .ok_or(NativeError::InternalError)?;

    Ok(vec![
        Region {
            left: root.left,
            top: root.top,
            width: half_width,
            height: root.height,
            depth,
        },
        Region {
            left: right,
            top: root.top,
            width: half_width,
            height: root.height,
            depth,
        },
        Region {
            left: root.left,
            top: root.top,
            width: root.width,
            height: half_height,
            depth,
        },
        Region {
            left: root.left,
            top: bottom,
            width: root.width,
            height: half_height,
            depth,
        },
        Region {
            left: root.left,
            top: root.top,
            width: half_width,
            height: half_height,
            depth,
        },
        Region {
            left: right,
            top: root.top,
            width: half_width,
            height: half_height,
            depth,
        },
        Region {
            left: root.left,
            top: bottom,
            width: half_width,
            height: half_height,
            depth,
        },
        Region {
            left: right,
            top: bottom,
            width: half_width,
            height: half_height,
            depth,
        },
        Region {
            left: center_left,
            top: center_top,
            width: half_width,
            height: half_height,
            depth,
        },
    ])
}

pub(crate) fn decode_multiple(
    image: DynamicImage,
    options: &NativeOptions,
) -> Result<Vec<RXingResult>, NativeError> {
    let image = decode::into_luminance_image(image, options.max_alloc_bytes)?;
    let root = Region::root(image.width(), image.height());
    let mut decoder = ImageRegionDecoder {
        image: &image,
        options,
    };

    scan_regions(root, options.max_results, &mut decoder)
}

struct ImageRegionDecoder<'a> {
    image: &'a DynamicImage,
    options: &'a NativeOptions,
}

impl RegionDecoder for ImageRegionDecoder<'_> {
    fn decode(&mut self, region: Region) -> Result<Option<RXingResult>, NativeError> {
        let cropped = self
            .image
            .crop_imm(region.left, region.top, region.width, region.height);

        decode::decode_first(cropped, self.options)
    }

    fn equivalent(&self, left: &RXingResult, right: &RXingResult) -> bool {
        if !same_result_identity(left, right) {
            return false;
        }

        if equivalent_points(left.getPoints(), right.getPoints()) {
            return true;
        }

        matches!(
            left.getBarcodeFormat(),
            BarcodeFormat::CODE_128 | BarcodeFormat::EAN_13
        ) && equivalent_scanlines(left.getPoints(), right.getPoints())
            && scanlines_connected(self.image, left.getPoints(), right.getPoints())
    }
}

fn translate_result(
    result: RXingResult,
    x_offset: u32,
    y_offset: u32,
) -> Result<RXingResult, NativeError> {
    let mut translated = Vec::with_capacity(result.getPoints().len());
    let x_offset = x_offset as f32;
    let y_offset = y_offset as f32;

    for source in result.getPoints() {
        let x = source.x + x_offset;
        let y = source.y + y_offset;

        if !x.is_finite() || !y.is_finite() {
            return Err(NativeError::InternalError);
        }

        translated.push(point(x, y));
    }

    Ok(result.with_point(translated))
}

fn child_regions(parent: Region, points: &[Point]) -> Result<Vec<Region>, NativeError> {
    if points.is_empty() || parent.depth >= MAX_DEPTH {
        return Ok(Vec::new());
    }

    let mut min_x = parent.width as f32;
    let mut min_y = parent.height as f32;
    let mut max_x = 0.0_f32;
    let mut max_y = 0.0_f32;

    for point in points {
        if !point.x.is_finite()
            || !point.y.is_finite()
            || point.x < 0.0
            || point.y < 0.0
            || point.x > parent.width as f32
            || point.y > parent.height as f32
        {
            return Err(NativeError::InternalError);
        }

        min_x = min_x.min(point.x);
        min_y = min_y.min(point.y);
        max_x = max_x.max(point.x);
        max_y = max_y.max(point.y);
    }

    let left_width = min_x.floor() as u32;
    let above_height = min_y.floor() as u32;
    let right_start = max_x.ceil() as u32;
    let below_start = max_y.ceil() as u32;
    let next_depth = parent
        .depth
        .checked_add(1)
        .ok_or(NativeError::InternalError)?;
    let mut children = Vec::with_capacity(4);

    if left_width > MIN_REGION_MARGIN {
        children.push(Region {
            left: parent.left,
            top: parent.top,
            width: left_width,
            height: parent.height,
            depth: next_depth,
        });
    }

    if above_height > MIN_REGION_MARGIN {
        children.push(Region {
            left: parent.left,
            top: parent.top,
            width: parent.width,
            height: above_height,
            depth: next_depth,
        });
    }

    if parent.width.saturating_sub(right_start) > MIN_REGION_MARGIN {
        children.push(Region {
            left: parent
                .left
                .checked_add(right_start)
                .ok_or(NativeError::InternalError)?,
            top: parent.top,
            width: parent.width - right_start,
            height: parent.height,
            depth: next_depth,
        });
    }

    if parent.height.saturating_sub(below_start) > MIN_REGION_MARGIN {
        children.push(Region {
            left: parent.left,
            top: parent
                .top
                .checked_add(below_start)
                .ok_or(NativeError::InternalError)?,
            width: parent.width,
            height: parent.height - below_start,
            depth: next_depth,
        });
    }

    Ok(children)
}

fn equivalent_results(left: &RXingResult, right: &RXingResult) -> bool {
    same_result_identity(left, right) && equivalent_points(left.getPoints(), right.getPoints())
}

fn same_result_identity(left: &RXingResult, right: &RXingResult) -> bool {
    if left.getBarcodeFormat() != right.getBarcodeFormat() {
        return false;
    }

    if !left.getRawBytes().is_empty() && !right.getRawBytes().is_empty() {
        left.getRawBytes() == right.getRawBytes()
    } else {
        left.getText() == right.getText()
    }
}

pub(crate) fn scanlines_connected(image: &DynamicImage, left: &[Point], right: &[Point]) -> bool {
    const MAX_X_SAMPLES: u32 = 128;
    const LUMA_THRESHOLD: u8 = 128;

    let Some(image) = image.as_luma8() else {
        return false;
    };
    let Some(left) = normalized_scanline(left) else {
        return false;
    };
    let Some(right) = normalized_scanline(right) else {
        return false;
    };

    if !left.horizontal || !right.horizontal {
        return false;
    }

    let x_start = left.primary_start.max(right.primary_start).floor().max(0.0) as u32;
    let x_end = left
        .primary_end
        .min(right.primary_end)
        .ceil()
        .min(image.width().saturating_sub(1) as f32) as u32;
    let y_start = left.secondary.min(right.secondary).floor().max(0.0) as u32;
    let y_end = left
        .secondary
        .max(right.secondary)
        .ceil()
        .min(image.height().saturating_sub(1) as f32) as u32;

    if x_start >= x_end || y_start > y_end {
        return false;
    }

    let span = x_end - x_start + 1;
    let samples = span.min(MAX_X_SAMPLES);
    let required_contrast = (samples / 20).max(1);

    for y in y_start..=y_end {
        let mut dark = 0;

        for sample in 0..samples {
            let x = if samples == 1 {
                x_start
            } else {
                x_start + sample * (span - 1) / (samples - 1)
            };

            let [luma] = image.get_pixel(x, y).0;
            if luma < LUMA_THRESHOLD {
                dark += 1;
            }
        }

        let light = samples - dark;
        if dark < required_contrast || light < required_contrast {
            return false;
        }
    }

    true
}

fn equivalent_points(left: &[Point], right: &[Point]) -> bool {
    if left.len() != right.len() {
        return false;
    }

    left.iter().zip(right).all(|(left, right)| {
        (left.x - right.x).abs() <= POINT_EPSILON && (left.y - right.y).abs() <= POINT_EPSILON
    })
}

fn equivalent_scanlines(left: &[Point], right: &[Point]) -> bool {
    let Some(left) = normalized_scanline(left) else {
        return false;
    };
    let Some(right) = normalized_scanline(right) else {
        return false;
    };

    if left.horizontal != right.horizontal
        || (left.primary_start - right.primary_start).abs() > POINT_EPSILON
        || (left.primary_end - right.primary_end).abs() > POINT_EPSILON
    {
        return false;
    }

    let length =
        (left.primary_end - left.primary_start).max(right.primary_end - right.primary_start);
    (left.secondary - right.secondary).abs()
        <= (length * ONE_D_SCANLINE_TOLERANCE_RATIO).max(POINT_EPSILON)
}

struct Scanline {
    horizontal: bool,
    primary_start: f32,
    primary_end: f32,
    secondary: f32,
}

fn normalized_scanline(points: &[Point]) -> Option<Scanline> {
    let [start, end] = points else {
        return None;
    };

    if !start.x.is_finite() || !start.y.is_finite() || !end.x.is_finite() || !end.y.is_finite() {
        return None;
    }

    let horizontal = (end.x - start.x).abs() >= (end.y - start.y).abs();
    let (primary_start, primary_end, secondary) = if horizontal {
        (
            start.x.min(end.x),
            start.x.max(end.x),
            (start.y + end.y) / 2.0,
        )
    } else {
        (
            start.y.min(end.y),
            start.y.max(end.y),
            (start.x + end.x) / 2.0,
        )
    };

    Some(Scanline {
        horizontal,
        primary_start,
        primary_end,
        secondary,
    })
}
