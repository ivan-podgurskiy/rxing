use crate::error::{NativeError, NativeLimit};
use crate::options::NativeOptions;
use image::error::LimitErrorKind;
use image::{DynamicImage, GenericImageView, ImageBuffer, ImageError, ImageReader, Limits, Luma};
use rxing::{
    BarcodeFormat, Binarizer, BinaryBitmap, BufferedImageLuminanceSource, Exceptions, RXingResult,
    RXingResultMetadataType, RXingResultMetadataValue, Reader,
    common::HybridBinarizer,
    datamatrix::DataMatrixReader,
    oned::{Code128Reader, EAN13Reader},
    qrcode::QRCodeReader,
};
use std::io::Cursor;

pub(crate) fn inspect_and_decode(
    bytes: &[u8],
    options: &NativeOptions,
) -> Result<DynamicImage, NativeError> {
    let input_len = u64::try_from(bytes.len())
        .map_err(|_| NativeError::LimitExceeded(NativeLimit::InputBytes))?;

    if input_len > options.max_input_bytes {
        return Err(NativeError::LimitExceeded(NativeLimit::InputBytes));
    }

    let format = image::guess_format(bytes).map_err(|_| NativeError::InvalidImage)?;
    let (width, height) = inspect_dimensions(bytes, format, options)?;

    if width > options.max_width {
        return Err(NativeError::LimitExceeded(NativeLimit::Width));
    }

    if height > options.max_height {
        return Err(NativeError::LimitExceeded(NativeLimit::Height));
    }

    checked_pixels(width, height, options.max_pixels)?;

    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(options.max_width);
    limits.max_image_height = Some(options.max_height);
    limits.max_alloc = Some(options.max_alloc_bytes);
    reader.limits(limits);

    reader.decode().map_err(classify_decode_error)
}

pub(crate) fn inspect_dimensions(
    bytes: &[u8],
    format: image::ImageFormat,
    options: &NativeOptions,
) -> Result<(u32, u32), NativeError> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_alloc = Some(options.max_alloc_bytes);
    reader.limits(limits);

    reader.into_dimensions().map_err(classify_decode_error)
}

pub(crate) fn decode_first(
    image: DynamicImage,
    options: &NativeOptions,
) -> Result<Option<RXingResult>, NativeError> {
    let source = BufferedImageLuminanceSource::new(image);
    let mut bitmap = BinaryBitmap::new(HybridBinarizer::new(source));
    let hints = options.decode_hints();

    if let Some(result) = decode_supported_formats(&mut bitmap, options, &hints)? {
        return Ok(Some(result));
    }

    if options.try_inverted() {
        bitmap.get_black_matrix_mut().flip_self();

        if let Some(mut result) = decode_supported_formats(&mut bitmap, options, &hints)? {
            result.putMetadata(
                RXingResultMetadataType::IS_INVERTED,
                RXingResultMetadataValue::IsInverted(true),
            );
            return Ok(Some(result));
        }
    }

    Ok(None)
}

pub(crate) fn into_luminance_image(
    source: DynamicImage,
    max_alloc_bytes: u64,
) -> Result<DynamicImage, NativeError> {
    let width = source.width();
    let height = source.height();
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(NativeError::LimitExceeded(NativeLimit::AllocBytes))?;
    let source_bytes = u64::try_from(source.as_bytes().len())
        .map_err(|_| NativeError::LimitExceeded(NativeLimit::AllocBytes))?;
    let conversion_output_bytes = if matches!(&source, DynamicImage::ImageLuma8(_)) {
        0
    } else {
        pixels
    };
    let conversion_peak = source_bytes
        .checked_add(conversion_output_bytes)
        .ok_or(NativeError::LimitExceeded(NativeLimit::AllocBytes))?;
    let scan_peak = pixels
        .checked_mul(2)
        .ok_or(NativeError::LimitExceeded(NativeLimit::AllocBytes))?;
    check_allocation(conversion_peak.max(scan_peak), max_alloc_bytes)?;

    let raster = match source {
        DynamicImage::ImageLuma8(image) => image,
        DynamicImage::ImageLumaA8(image) => {
            let mut raster: ImageBuffer<_, Vec<_>> = ImageBuffer::new(width, height);

            for (source, target) in image.pixels().zip(raster.pixels_mut()) {
                let [luma, alpha] = source.0;
                *target = if alpha == 0 {
                    Luma([u8::MAX])
                } else {
                    Luma([luma.saturating_mul(alpha)])
                };
            }

            raster
        }
        DynamicImage::ImageLuma16(image) => {
            let mut raster: ImageBuffer<_, Vec<_>> = ImageBuffer::new(width, height);

            for (source, target) in image.pixels().zip(raster.pixels_mut()) {
                let [luma] = source.0;
                *target = Luma([(luma / u16::from(u8::MAX)) as u8]);
            }

            raster
        }
        DynamicImage::ImageLumaA16(image) => {
            let mut raster: ImageBuffer<_, Vec<_>> = ImageBuffer::new(width, height);

            for (source, target) in image.pixels().zip(raster.pixels_mut()) {
                let [luma, alpha] = source.0;
                *target = if alpha == 0 {
                    Luma([u8::MAX])
                } else {
                    Luma([(luma.saturating_mul(alpha) / u16::from(u8::MAX)) as u8])
                };
            }

            raster
        }
        source => {
            let mut raster: ImageBuffer<_, Vec<_>> = ImageBuffer::new(width, height);

            for (x, y, target) in raster.enumerate_pixels_mut() {
                let [red, green, blue, alpha] = source.get_pixel(x, y).0;
                *target = if alpha == 0 {
                    Luma([u8::MAX])
                } else {
                    Luma([((306 * u64::from(red)
                        + 601 * u64::from(green)
                        + 117 * u64::from(blue)
                        + 0x200)
                        >> 10) as u8])
                };
            }

            raster
        }
    };

    Ok(DynamicImage::ImageLuma8(raster))
}

fn check_allocation(bytes: u64, max_alloc_bytes: u64) -> Result<(), NativeError> {
    if bytes > max_alloc_bytes {
        Err(NativeError::LimitExceeded(NativeLimit::AllocBytes))
    } else {
        Ok(())
    }
}

fn decode_supported_formats<B: Binarizer>(
    bitmap: &mut BinaryBitmap<B>,
    options: &NativeOptions,
    hints: &rxing::DecodeHints,
) -> Result<Option<RXingResult>, NativeError> {
    if options.supports(BarcodeFormat::QR_CODE)
        && let Some(result) =
            classify_recognition_result(QRCodeReader.decode_with_hints(bitmap, hints))?
    {
        return Ok(Some(result));
    }

    if options.supports(BarcodeFormat::DATA_MATRIX)
        && let Some(result) =
            classify_recognition_result(DataMatrixReader.decode_with_hints(bitmap, hints))?
    {
        return Ok(Some(result));
    }

    if options.supports(BarcodeFormat::CODE_128)
        && let Some(result) =
            classify_recognition_result(Code128Reader.decode_with_hints(bitmap, hints))?
    {
        return Ok(Some(result));
    }

    if options.supports(BarcodeFormat::EAN_13)
        && let Some(result) =
            classify_recognition_result(EAN13Reader.decode_with_hints(bitmap, hints))?
    {
        return Ok(Some(result));
    }

    Ok(None)
}

pub(crate) fn classify_recognition_result(
    result: Result<RXingResult, Exceptions>,
) -> Result<Option<RXingResult>, NativeError> {
    match result {
        Ok(result) => Ok(Some(result)),
        Err(
            Exceptions::NotFoundException(_)
            | Exceptions::ChecksumException(_)
            | Exceptions::FormatException(_),
        ) => Ok(None),
        Err(_) => Err(NativeError::InternalError),
    }
}

pub(crate) fn checked_pixels(width: u32, height: u32, max_pixels: u64) -> Result<u64, NativeError> {
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or(NativeError::LimitExceeded(NativeLimit::Pixels))?;

    if pixels > max_pixels {
        Err(NativeError::LimitExceeded(NativeLimit::Pixels))
    } else {
        Ok(pixels)
    }
}

pub(crate) fn classify_decode_error(error: ImageError) -> NativeError {
    match error {
        ImageError::Limits(limit) if limit.kind() == LimitErrorKind::InsufficientMemory => {
            NativeError::LimitExceeded(NativeLimit::AllocBytes)
        }
        _ => NativeError::InvalidImage,
    }
}
