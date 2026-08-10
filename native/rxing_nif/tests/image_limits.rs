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
        ean_13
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
#[path = "../src/options.rs"]
mod options;

use decode::{checked_pixels, inspect_and_decode};
use error::{NativeError, NativeLimit};
use formats::NativeFormat;
use image::error::{LimitError, LimitErrorKind};
use image::{DynamicImage, ImageFormat};
use options::{NativeOptions, RawOptions};
use std::io::Cursor;

fn options() -> NativeOptions {
    NativeOptions::try_from(RawOptions {
        formats: vec![NativeFormat::QrCode],
        try_harder: false,
        try_inverted: false,
        max_results: 1,
        max_input_bytes: 1024 * 1024,
        max_width: 100,
        max_height: 100,
        max_pixels: 10_000,
        max_alloc_bytes: 1024 * 1024,
    })
    .expect("test options must be valid")
}

fn encoded_image(format: ImageFormat, width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(width, height)
        .write_to(&mut bytes, format)
        .expect("test image must encode");
    bytes.into_inner()
}

#[test]
fn image_invalid_bodies_are_rejected() {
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
fn image_enabled_formats_are_detected_from_content() {
    for format in [
        ImageFormat::Png,
        ImageFormat::Jpeg,
        ImageFormat::Gif,
        ImageFormat::Bmp,
        ImageFormat::WebP,
    ] {
        let bytes = encoded_image(format, 2, 3);
        let decoded = inspect_and_decode(&bytes, &options()).expect("image must decode");

        assert_eq!((decoded.width(), decoded.height()), (2, 3));
    }
}

#[test]
fn image_input_byte_limit_is_enforced_before_decoding() {
    let bytes = encoded_image(ImageFormat::Png, 2, 3);
    let mut constrained = options();
    constrained.max_input_bytes = (bytes.len() - 1) as u64;

    assert_eq!(
        inspect_and_decode(&bytes, &constrained),
        Err(NativeError::LimitExceeded(NativeLimit::InputBytes))
    );
}

#[test]
fn image_dimension_limits_are_enforced() {
    let bytes = encoded_image(ImageFormat::Png, 2, 3);

    let mut width_constrained = options();
    width_constrained.max_width = 1;
    assert_eq!(
        inspect_and_decode(&bytes, &width_constrained),
        Err(NativeError::LimitExceeded(NativeLimit::Width))
    );

    let mut height_constrained = options();
    height_constrained.max_height = 2;
    assert_eq!(
        inspect_and_decode(&bytes, &height_constrained),
        Err(NativeError::LimitExceeded(NativeLimit::Height))
    );
}

#[test]
fn image_pixel_limit_uses_the_checked_area() {
    assert_eq!(
        checked_pixels(2, 3, 5),
        Err(NativeError::LimitExceeded(NativeLimit::Pixels))
    );
    assert_eq!(checked_pixels(2, 3, 6), Ok(6));
    assert_eq!(
        checked_pixels(u32::MAX, u32::MAX, u64::MAX),
        Ok(u64::from(u32::MAX) * u64::from(u32::MAX))
    );
}

#[test]
fn image_allocation_limit_is_enforced() {
    let bytes = encoded_image(ImageFormat::Png, 2, 3);
    let mut constrained = options();
    constrained.max_alloc_bytes = 1;

    assert_eq!(
        inspect_and_decode(&bytes, &constrained),
        Err(NativeError::LimitExceeded(NativeLimit::AllocBytes))
    );
}

#[test]
fn image_dimension_inspection_obeys_the_allocation_limit() {
    let bytes = encoded_image(ImageFormat::Png, 2, 3);
    let mut constrained = options();
    constrained.max_alloc_bytes = 1;

    assert_eq!(
        decode::inspect_dimensions(&bytes, ImageFormat::Png, &constrained),
        Err(NativeError::LimitExceeded(NativeLimit::AllocBytes))
    );
}

#[test]
fn image_only_memory_limit_errors_are_allocation_limits() {
    assert_eq!(
        decode::classify_decode_error(image::ImageError::Limits(LimitError::from_kind(
            LimitErrorKind::InsufficientMemory
        ))),
        NativeError::LimitExceeded(NativeLimit::AllocBytes)
    );
    assert_eq!(
        decode::classify_decode_error(image::ImageError::Limits(LimitError::from_kind(
            LimitErrorKind::DimensionError
        ))),
        NativeError::InvalidImage
    );
}

#[test]
fn native_decode_is_registered_on_the_dirty_cpu_scheduler() {
    let source = include_str!("../src/lib.rs");

    assert!(source.contains("#[rustler::nif(schedule = \"DirtyCpu\")]\nfn decode<'a>"));
}
