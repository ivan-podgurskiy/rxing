mod atoms {
    rustler::atoms! {
        internal_error,
        invalid_image,
        invalid_option,
        limit_exceeded,
        options,
        formats,
        max_results,
        max_input_bytes,
        max_width,
        max_height,
        max_pixels,
        max_alloc_bytes,
        qr_code,
        data_matrix,
        code_128,
        ean_13,
        format,
        text,
        raw_bytes,
        points,
        metadata,
        x,
        y,
        orientation,
        byte_segments,
        error_correction_level,
        structured_append_sequence,
        structured_append_parity,
        symbology_identifier,
        is_inverted,
        is_mirrored
    }
}

#[allow(dead_code)]
#[path = "../src/decode.rs"]
mod decode;
#[allow(dead_code)]
#[path = "../src/error.rs"]
mod error;
#[path = "../src/formats.rs"]
mod formats;
#[path = "../src/multi.rs"]
mod multi;
#[path = "../src/options.rs"]
mod options;
#[allow(dead_code)]
#[path = "../src/result.rs"]
mod result;

use error::{NativeError, NativeLimit};
use formats::NativeFormat;
use multi::{Region, RegionDecoder, decode_multiple, scan_regions, scanlines_connected};
use options::{NativeOptions, RawOptions};
use result::NativeResult;
use rxing::{BarcodeFormat, RXingResult, point};
use std::collections::VecDeque;
use std::path::PathBuf;

fn options(formats: Vec<NativeFormat>, max_results: u64) -> NativeOptions {
    options_with_max_alloc(formats, max_results, 64 * 1024 * 1024)
}

fn options_with_max_alloc(
    formats: Vec<NativeFormat>,
    max_results: u64,
    max_alloc_bytes: u64,
) -> NativeOptions {
    NativeOptions::try_from(RawOptions {
        formats,
        try_harder: false,
        try_inverted: false,
        max_results,
        max_input_bytes: 2 * 1024 * 1024,
        max_width: 2000,
        max_height: 2000,
        max_pixels: 4_000_000,
        max_alloc_bytes,
    })
    .expect("test options must be valid")
}

fn fixture(name: &str) -> image::DynamicImage {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/fixtures")
        .join(name);

    image::open(path).expect("fixture must decode")
}

fn barcode(text: &str, raw: &[u8], points: &[(f32, f32)]) -> RXingResult {
    barcode_with_format(text, raw, points, BarcodeFormat::QR_CODE)
}

fn barcode_with_format(
    text: &str,
    raw: &[u8],
    points: &[(f32, f32)],
    format: BarcodeFormat,
) -> RXingResult {
    RXingResult::new(
        text,
        raw.to_vec(),
        points.iter().map(|(x, y)| point(*x, *y)).collect(),
        format,
    )
}

#[derive(Default)]
struct ScriptedDecoder {
    calls: Vec<Region>,
    responses: VecDeque<Result<Option<RXingResult>, NativeError>>,
}

impl ScriptedDecoder {
    fn with_responses(responses: Vec<Result<Option<RXingResult>, NativeError>>) -> Self {
        Self {
            calls: Vec::new(),
            responses: responses.into(),
        }
    }
}

impl RegionDecoder for ScriptedDecoder {
    fn decode(&mut self, region: Region) -> Result<Option<RXingResult>, NativeError> {
        self.calls.push(region);
        self.responses.pop_front().unwrap_or(Ok(None))
    }
}

#[test]
fn multi_scan_never_starts_another_region_after_reaching_the_limit() {
    let root = Region::root(500, 500);
    let first = barcode(
        "first",
        b"first",
        &[
            (150.0, 150.0),
            (250.0, 150.0),
            (250.0, 250.0),
            (150.0, 250.0),
        ],
    );
    let mut decoder = ScriptedDecoder::with_responses(vec![Ok(Some(first)), Ok(None)]);

    let results = scan_regions(root, 1, &mut decoder).expect("scan must succeed");

    assert_eq!(results.len(), 1);
    assert_eq!(decoder.calls, vec![root]);
}

#[test]
fn multi_scan_checks_seed_regions_when_the_full_image_is_a_miss() {
    let root = Region::root(600, 320);
    let found = barcode("found", b"found", &[(20.0, 30.0), (40.0, 50.0)]);
    let mut decoder = ScriptedDecoder::with_responses(vec![Ok(None), Ok(Some(found))]);

    let results = scan_regions(root, 1, &mut decoder).expect("scan must succeed");

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].getText(), "found");
    assert_eq!(decoder.calls.len(), 2);
    assert_eq!(decoder.calls[0], root);
}

#[test]
fn multi_scan_deduplicates_equivalent_results() {
    let root = Region::root(500, 500);
    let first = barcode(
        "first",
        b"first",
        &[
            (150.0, 150.0),
            (250.0, 150.0),
            (250.0, 250.0),
            (150.0, 250.0),
        ],
    );
    let duplicate_a = barcode("duplicate", b"", &[]);
    let duplicate_b = barcode("duplicate", b"", &[]);
    let mut decoder = ScriptedDecoder::with_responses(vec![
        Ok(Some(first)),
        Ok(Some(duplicate_a)),
        Ok(Some(duplicate_b)),
        Ok(None),
        Ok(None),
    ]);

    let results = scan_regions(root, 10, &mut decoder).expect("scan must succeed");

    assert_eq!(
        results.iter().map(RXingResult::getText).collect::<Vec<_>>(),
        ["first", "duplicate"]
    );
}

#[test]
fn multi_scan_explores_children_of_duplicate_detections() {
    let root = Region::root(500, 500);
    let first = barcode(
        "first",
        b"first",
        &[
            (150.0, 150.0),
            (250.0, 150.0),
            (250.0, 250.0),
            (150.0, 250.0),
        ],
    );
    let duplicate_a = barcode(
        "shared",
        b"shared",
        &[(20.0, 120.0), (30.0, 120.0), (30.0, 130.0), (20.0, 130.0)],
    );
    let duplicate_b = barcode(
        "shared",
        b"shared",
        &[(20.0, 120.0), (30.0, 120.0), (30.0, 130.0), (20.0, 130.0)],
    );
    let unique = barcode("unique", b"unique", &[]);
    let mut decoder = ScriptedDecoder::with_responses(vec![
        Ok(Some(first)),
        Ok(Some(duplicate_a)),
        Ok(Some(duplicate_b)),
        Ok(None),
        Ok(None),
        Ok(None),
        Ok(None),
        Ok(None),
        Ok(Some(unique)),
    ]);

    let results = scan_regions(root, 10, &mut decoder).expect("scan must succeed");

    assert_eq!(
        results.iter().map(RXingResult::getText).collect::<Vec<_>>(),
        ["first", "shared", "unique"]
    );
}

#[test]
fn multi_scan_deduplicates_exact_one_dimensional_scanlines() {
    let root = Region::root(500, 500);
    let first = barcode(
        "first",
        b"first",
        &[
            (150.0, 150.0),
            (250.0, 150.0),
            (250.0, 250.0),
            (150.0, 250.0),
        ],
    );
    let scanline_a = barcode_with_format(
        "shared",
        b"shared",
        &[(10.0, 10.0), (100.0, 10.0)],
        BarcodeFormat::CODE_128,
    );
    let scanline_b = barcode_with_format(
        "shared",
        b"shared",
        &[(10.0, 10.0), (100.0, 10.0)],
        BarcodeFormat::CODE_128,
    );
    let mut decoder = ScriptedDecoder::with_responses(vec![
        Ok(Some(first)),
        Ok(Some(scanline_a)),
        Ok(Some(scanline_b)),
    ]);

    let results = scan_regions(root, 10, &mut decoder).expect("scan must succeed");

    assert_eq!(
        results.iter().map(RXingResult::getText).collect::<Vec<_>>(),
        ["first", "shared"]
    );
}

#[test]
fn multi_scan_keeps_stacked_equal_symbols_from_overlapping_sibling_regions() {
    let root = Region::root(500, 500);
    let first = barcode(
        "first",
        b"first",
        &[
            (150.0, 150.0),
            (250.0, 150.0),
            (250.0, 250.0),
            (150.0, 250.0),
        ],
    );
    let upper = barcode_with_format(
        "shared",
        b"shared",
        &[(10.0, 10.0), (100.0, 10.0)],
        BarcodeFormat::CODE_128,
    );
    let lower = barcode_with_format(
        "shared",
        b"shared",
        &[(10.0, 40.0), (100.0, 40.0)],
        BarcodeFormat::CODE_128,
    );
    let mut decoder =
        ScriptedDecoder::with_responses(vec![Ok(Some(first)), Ok(Some(upper)), Ok(Some(lower))]);

    let results = scan_regions(root, 10, &mut decoder).expect("scan must succeed");

    assert_eq!(
        results.iter().map(RXingResult::getText).collect::<Vec<_>>(),
        ["first", "shared", "shared"]
    );
}

#[test]
fn multi_scan_keeps_equal_payloads_at_distinct_locations() {
    let root = Region::root(500, 500);
    let first = barcode(
        "first",
        b"first",
        &[
            (150.0, 150.0),
            (250.0, 150.0),
            (250.0, 250.0),
            (150.0, 250.0),
        ],
    );
    let symbol_a = barcode_with_format(
        "shared",
        b"shared",
        &[(10.0, 10.0), (100.0, 10.0)],
        BarcodeFormat::CODE_128,
    );
    let symbol_b = barcode_with_format(
        "shared",
        b"shared",
        &[(300.0, 10.0), (390.0, 10.0)],
        BarcodeFormat::CODE_128,
    );
    let mut decoder = ScriptedDecoder::with_responses(vec![
        Ok(Some(first)),
        Ok(Some(symbol_a)),
        Ok(Some(symbol_b)),
    ]);

    let results = scan_regions(root, 10, &mut decoder).expect("scan must succeed");

    assert_eq!(
        results.iter().map(RXingResult::getText).collect::<Vec<_>>(),
        ["first", "shared", "shared"]
    );
}

#[test]
fn multi_scan_keeps_stacked_one_dimensional_symbols_with_equal_payloads() {
    let root = Region::root(500, 500);
    let first = barcode(
        "first",
        b"first",
        &[
            (150.0, 150.0),
            (250.0, 150.0),
            (250.0, 250.0),
            (150.0, 250.0),
        ],
    );
    let upper = barcode_with_format(
        "shared",
        b"shared",
        &[(100.0, 140.0), (400.0, 140.0)],
        BarcodeFormat::CODE_128,
    );
    let lower = barcode_with_format(
        "shared",
        b"shared",
        &[(100.0, 0.0), (400.0, 0.0)],
        BarcodeFormat::CODE_128,
    );
    let mut decoder = ScriptedDecoder::with_responses(vec![
        Ok(Some(first)),
        Ok(None),
        Ok(Some(upper)),
        Ok(None),
        Ok(Some(lower)),
    ]);

    let results = scan_regions(root, 10, &mut decoder).expect("scan must succeed");

    assert_eq!(
        results.iter().map(RXingResult::getText).collect::<Vec<_>>(),
        ["first", "shared", "shared"]
    );
}

#[test]
fn multi_scan_keeps_stacked_equal_symbols_found_in_root_and_child_regions() {
    let root = Region::root(500, 500);
    let upper = barcode_with_format(
        "shared",
        b"shared",
        &[(100.0, 140.0), (400.0, 140.0)],
        BarcodeFormat::CODE_128,
    );
    let lower = barcode_with_format(
        "shared",
        b"shared",
        &[(100.0, 110.0), (400.0, 110.0)],
        BarcodeFormat::CODE_128,
    );
    let mut decoder =
        ScriptedDecoder::with_responses(vec![Ok(Some(upper)), Ok(None), Ok(Some(lower))]);

    let results = scan_regions(root, 10, &mut decoder).expect("scan must succeed");

    assert_eq!(
        results.iter().map(RXingResult::getText).collect::<Vec<_>>(),
        ["shared", "shared"]
    );
}

#[test]
fn one_dimensional_scanline_connectivity_requires_unbroken_bar_contrast() {
    let mut image = image::GrayImage::from_pixel(20, 10, image::Luma([u8::MAX]));
    for y in 2..=7 {
        for x in (2..=18).step_by(2) {
            image.put_pixel(x, y, image::Luma([0]));
        }
    }
    let image = image::DynamicImage::ImageLuma8(image);
    let upper = [point(2.0, 2.0), point(18.0, 2.0)];
    let lower = [point(2.0, 7.0), point(18.0, 7.0)];

    assert!(scanlines_connected(&image, &upper, &lower));

    let mut separated = image.into_luma8();
    for x in 0..separated.width() {
        separated.put_pixel(x, 5, image::Luma([u8::MAX]));
    }

    assert!(!scanlines_connected(
        &image::DynamicImage::ImageLuma8(separated),
        &upper,
        &lower
    ));
}

#[test]
fn multi_scan_preserves_detection_and_point_order_across_region_misses() {
    let root = Region::root(500, 500);
    let first = barcode(
        "first",
        b"first",
        &[
            (150.0, 150.0),
            (250.0, 150.0),
            (250.0, 250.0),
            (150.0, 250.0),
        ],
    );
    let right = barcode("right", b"right", &[(10.0, 20.0), (30.0, 40.0)]);
    let below = barcode("below", b"below", &[(5.0, 10.0), (15.0, 20.0)]);
    let mut decoder = ScriptedDecoder::with_responses(vec![
        Ok(Some(first)),
        Ok(None),
        Ok(None),
        Ok(Some(right)),
        Ok(Some(below)),
    ]);

    let results = scan_regions(root, 3, &mut decoder).expect("scan must succeed");

    assert_eq!(
        results.iter().map(RXingResult::getText).collect::<Vec<_>>(),
        ["first", "right", "below"]
    );
    assert_eq!(
        results[1]
            .getPoints()
            .iter()
            .map(|point| (point.x, point.y))
            .collect::<Vec<_>>(),
        [(260.0, 20.0), (280.0, 40.0)]
    );
    assert_eq!(
        results[2]
            .getPoints()
            .iter()
            .map(|point| (point.x, point.y))
            .collect::<Vec<_>>(),
        [(5.0, 260.0), (15.0, 270.0)]
    );
}

#[test]
fn multi_decode_finds_multiple_qr_codes() {
    let decoded = decode_multiple(
        fixture("qr_multiple.png"),
        &options(vec![NativeFormat::QrCode], 10),
    )
    .expect("multi decode must succeed");
    let mut texts = decoded
        .into_iter()
        .map(NativeResult::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("results must normalize")
        .into_iter()
        .filter_map(|result| result.text)
        .collect::<Vec<_>>();
    texts.sort();

    assert_eq!(texts, ["Zażółć gęślą jaźń", "rxing-qr-basic"]);
}

#[test]
fn multi_decode_finds_and_filters_mixed_formats() {
    let decoded = decode_multiple(
        fixture("mixed_formats.png"),
        &options(vec![NativeFormat::QrCode, NativeFormat::Code128], 10),
    )
    .expect("multi decode must succeed");
    let mut values = decoded
        .into_iter()
        .map(NativeResult::try_from)
        .collect::<Result<Vec<_>, _>>()
        .expect("results must normalize")
        .into_iter()
        .map(|result| (result.format, result.text))
        .collect::<Vec<_>>();
    values.sort_by_key(|(format, _)| match format {
        NativeFormat::QrCode => 0,
        NativeFormat::Code128 => 1,
        NativeFormat::DataMatrix => 2,
        NativeFormat::Ean13 => 3,
    });

    assert_eq!(
        values,
        [
            (NativeFormat::QrCode, Some("rxing-qr-basic".to_owned())),
            (NativeFormat::Code128, Some("RXING-CODE128".to_owned())),
        ]
    );

    let filtered = decode_multiple(
        fixture("mixed_formats.png"),
        &options(vec![NativeFormat::Code128], 10),
    )
    .expect("filtered decode must succeed");

    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].getBarcodeFormat(), &BarcodeFormat::CODE_128);
    assert_eq!(filtered[0].getText(), "RXING-CODE128");
}

#[test]
fn multi_decode_honors_max_results_for_real_images() {
    let decoded = decode_multiple(
        fixture("qr_multiple.png"),
        &options(vec![NativeFormat::QrCode], 1),
    )
    .expect("limited decode must succeed");

    assert_eq!(decoded.len(), 1);
}

#[test]
fn multi_decode_checks_the_luminance_allocation_before_conversion() {
    let image = image::DynamicImage::new_rgba8(20, 20);
    let options = options_with_max_alloc(vec![NativeFormat::QrCode], 1, 399);

    assert_eq!(
        decode_multiple(image, &options),
        Err(NativeError::LimitExceeded(NativeLimit::AllocBytes))
    );
}

#[test]
fn multi_decode_accounts_for_source_and_luminance_buffers_during_conversion() {
    for (factory, required_bytes) in [
        (
            image::DynamicImage::new_rgb8 as fn(u32, u32) -> image::DynamicImage,
            400,
        ),
        (image::DynamicImage::new_rgba16, 900),
        (image::DynamicImage::new_luma_a8, 300),
    ] {
        let rejected = options_with_max_alloc(vec![NativeFormat::QrCode], 1, required_bytes - 1);
        assert_eq!(
            decode_multiple(factory(10, 10), &rejected),
            Err(NativeError::LimitExceeded(NativeLimit::AllocBytes))
        );

        let accepted = options_with_max_alloc(vec![NativeFormat::QrCode], 1, required_bytes);
        assert_eq!(decode_multiple(factory(10, 10), &accepted), Ok(Vec::new()));
    }
}
