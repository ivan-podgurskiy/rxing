use crate::error::{NativeError, NativeLimit};
use crate::options::NativeOptions;
use image::error::LimitErrorKind;
use image::{DynamicImage, ImageError, ImageReader, Limits};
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
