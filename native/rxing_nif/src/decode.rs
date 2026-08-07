use crate::error::{NativeError, NativeLimit};
use crate::options::NativeOptions;
use image::error::LimitErrorKind;
use image::{DynamicImage, ImageError, ImageReader, Limits};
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
    let (width, height) = ImageReader::with_format(Cursor::new(bytes), format)
        .into_dimensions()
        .map_err(|_| NativeError::InvalidImage)?;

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

fn classify_decode_error(error: ImageError) -> NativeError {
    match error {
        ImageError::Limits(limit) if limit.kind() == LimitErrorKind::InsufficientMemory => {
            NativeError::LimitExceeded(NativeLimit::AllocBytes)
        }
        _ => NativeError::InvalidImage,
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

#[cfg(test)]
mod tests {
    use super::{checked_pixels, classify_decode_error, inspect_and_decode};
    use crate::error::{NativeError, NativeLimit};
    use crate::formats::NativeFormat;
    use crate::options::{NativeOptions, RawOptions};
    use image::error::{LimitError, LimitErrorKind};
    use image::{DynamicImage, ImageFormat};
    use std::io::Cursor;

    fn options() -> NativeOptions {
        NativeOptions::try_from(RawOptions {
            formats: vec![NativeFormat::QrCode],
            try_harder: false,
            try_inverted: false,
            max_results: 1,
            max_input_bytes: 1024,
            max_width: 100,
            max_height: 100,
            max_pixels: 10_000,
            max_alloc_bytes: 1024 * 1024,
        })
        .expect("test options must be valid")
    }

    fn encoded_image(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::new_rgb8(width, height)
            .write_to(&mut bytes, ImageFormat::Png)
            .expect("test image must encode");
        bytes.into_inner()
    }

    #[test]
    fn image_invalid_bytes_are_rejected() {
        for bytes in [
            &[][..],
            b"not an image",
            b"\x89PNG\r\n\x1a\ncorrupt",
            b"\xff\xd8\xffcorrupt",
        ] {
            assert_eq!(
                inspect_and_decode(bytes, &options()),
                Err(NativeError::InvalidImage)
            );
        }
    }

    #[test]
    fn image_enabled_formats_decode_from_content() {
        for format in [
            ImageFormat::Png,
            ImageFormat::Jpeg,
            ImageFormat::Gif,
            ImageFormat::Bmp,
            ImageFormat::WebP,
        ] {
            let mut bytes = Cursor::new(Vec::new());
            DynamicImage::new_rgb8(2, 3)
                .write_to(&mut bytes, format)
                .expect("test image must encode");

            let decoded =
                inspect_and_decode(bytes.get_ref(), &options()).expect("image must decode");

            assert_eq!((decoded.width(), decoded.height()), (2, 3));
        }
    }

    #[test]
    fn image_input_byte_limit_is_enforced() {
        let bytes = encoded_image(2, 3);
        let mut options = options();
        options.max_input_bytes = (bytes.len() - 1) as u64;

        assert_eq!(
            inspect_and_decode(&bytes, &options),
            Err(NativeError::LimitExceeded(NativeLimit::InputBytes))
        );
    }

    #[test]
    fn image_dimension_limits_are_enforced() {
        let bytes = encoded_image(2, 3);

        let mut width_options = options();
        width_options.max_width = 1;
        assert_eq!(
            inspect_and_decode(&bytes, &width_options),
            Err(NativeError::LimitExceeded(NativeLimit::Width))
        );

        let mut height_options = options();
        height_options.max_height = 2;
        assert_eq!(
            inspect_and_decode(&bytes, &height_options),
            Err(NativeError::LimitExceeded(NativeLimit::Height))
        );
    }

    #[test]
    fn image_pixel_limit_is_enforced() {
        assert_eq!(
            checked_pixels(2, 3, 5),
            Err(NativeError::LimitExceeded(NativeLimit::Pixels))
        );
        assert_eq!(checked_pixels(2, 3, 6), Ok(6));
    }

    #[test]
    fn image_allocation_limit_is_classified() {
        let bytes = encoded_image(2, 3);
        let mut options = options();
        options.max_alloc_bytes = 1;

        assert_eq!(
            inspect_and_decode(&bytes, &options),
            Err(NativeError::LimitExceeded(NativeLimit::AllocBytes))
        );
    }

    #[test]
    fn image_only_memory_limit_errors_are_classified_as_allocation_limits() {
        assert_eq!(
            classify_decode_error(image::ImageError::Limits(LimitError::from_kind(
                LimitErrorKind::InsufficientMemory
            ))),
            NativeError::LimitExceeded(NativeLimit::AllocBytes)
        );
        assert_eq!(
            classify_decode_error(image::ImageError::Limits(LimitError::from_kind(
                LimitErrorKind::DimensionError
            ))),
            NativeError::InvalidImage
        );
    }
}
