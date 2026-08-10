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
#[path = "../src/options.rs"]
mod options;
#[path = "../src/result.rs"]
mod result;

use decode::{classify_recognition_result, decode_first};
use error::NativeError;
use formats::NativeFormat;
use image::DynamicImage;
use options::{NativeOptions, RawOptions};
use result::{NativeBinary, NativeMetadataKey, NativeMetadataValue, NativePoint, NativeResult};
use rxing::{
    BarcodeFormat, Exceptions, RXingResult, RXingResultMetadataType, RXingResultMetadataValue,
    point,
};
use std::path::PathBuf;

fn options() -> NativeOptions {
    NativeOptions::try_from(RawOptions {
        formats: vec![NativeFormat::QrCode],
        try_harder: false,
        try_inverted: false,
        max_results: 1,
        max_input_bytes: 1024 * 1024,
        max_width: 1000,
        max_height: 1000,
        max_pixels: 1_000_000,
        max_alloc_bytes: 16 * 1024 * 1024,
    })
    .expect("test options must be valid")
}

fn fixture(name: &str) -> DynamicImage {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/fixtures")
        .join(name);

    image::open(path).expect("fixture must decode")
}

#[test]
fn single_decode_recognizes_basic_and_unicode_qr_payloads() {
    for (name, text, raw_bytes) in [
        (
            "qr_basic.png",
            "rxing-qr-basic",
            b"rxing-qr-basic".as_slice(),
        ),
        (
            "qr_unicode.png",
            "Zażółć gęślą jaźń",
            "Zażółć gęślą jaźń".as_bytes(),
        ),
    ] {
        let decoded = decode_first(fixture(name), &options())
            .expect("recognition must not fail")
            .expect("fixture must contain a barcode");
        let native = NativeResult::try_from(decoded).expect("result must normalize");

        assert_eq!(native.format, NativeFormat::QrCode);
        assert_eq!(native.text.as_deref(), Some(text));
        assert_eq!(
            native.raw_bytes.as_ref().map(AsRef::as_ref),
            Some(raw_bytes)
        );
        assert!(!native.points.is_empty());
        assert!(
            native
                .points
                .iter()
                .all(|point| point.x.is_finite() && point.y.is_finite())
        );
    }
}

#[test]
fn single_decode_preserves_binary_qr_payload_bytes() {
    let decoded = decode_first(fixture("qr_binary.png"), &options())
        .expect("recognition must not fail")
        .expect("fixture must contain a barcode");
    let native = NativeResult::try_from(decoded).expect("result must normalize");

    assert_eq!(native.format, NativeFormat::QrCode);
    assert_eq!(
        native.raw_bytes,
        Some(NativeBinary::from(vec![
            0x72, 0x78, 0x69, 0x6e, 0x67, 0x00, 0xff, 0xfe, 0x80, 0x42,
        ]))
    );
}

#[test]
fn single_decode_returns_none_for_a_blank_image() {
    assert_eq!(
        decode_first(DynamicImage::new_luma8(100, 100), &options()),
        Ok(None)
    );
}

#[test]
fn single_decode_classifies_recognition_misses_without_exposing_errors() {
    for error in [
        Exceptions::NOT_FOUND,
        Exceptions::CHECKSUM,
        Exceptions::FORMAT,
    ] {
        assert_eq!(classify_recognition_result(Err(error)), Ok(None));
    }

    assert_eq!(
        classify_recognition_result(Err(Exceptions::RUNTIME)),
        Err(NativeError::InternalError)
    );
}

#[test]
fn native_result_normalizes_only_the_approved_shape() {
    let mut upstream = RXingResult::new(
        "",
        vec![],
        vec![point(1.25, 2.5), point(3.75, 4.5)],
        BarcodeFormat::QR_CODE,
    );

    for (key, value) in [
        (
            RXingResultMetadataType::ORIENTATION,
            RXingResultMetadataValue::Orientation(90),
        ),
        (
            RXingResultMetadataType::BYTE_SEGMENTS,
            RXingResultMetadataValue::ByteSegments(vec![vec![0x00, 0xff], vec![0x42]]),
        ),
        (
            RXingResultMetadataType::ERROR_CORRECTION_LEVEL,
            RXingResultMetadataValue::ErrorCorrectionLevel("M".to_owned()),
        ),
        (
            RXingResultMetadataType::STRUCTURED_APPEND_SEQUENCE,
            RXingResultMetadataValue::StructuredAppendSequence(2),
        ),
        (
            RXingResultMetadataType::STRUCTURED_APPEND_PARITY,
            RXingResultMetadataValue::StructuredAppendParity(7),
        ),
        (
            RXingResultMetadataType::SYMBOLOGY_IDENTIFIER,
            RXingResultMetadataValue::SymbologyIdentifier("]Q1".to_owned()),
        ),
        (
            RXingResultMetadataType::IS_INVERTED,
            RXingResultMetadataValue::IsInverted(true),
        ),
        (
            RXingResultMetadataType::IS_MIRRORED,
            RXingResultMetadataValue::IsMirrored(false),
        ),
        (
            RXingResultMetadataType::ISSUE_NUMBER,
            RXingResultMetadataValue::IssueNumber(99),
        ),
    ] {
        upstream.putMetadata(key, value);
    }

    let native = NativeResult::try_from(upstream).expect("supported result must normalize");

    assert_eq!(native.text, None);
    assert_eq!(native.raw_bytes, None);
    assert_eq!(
        native.points,
        vec![
            NativePoint { x: 1.25, y: 2.5 },
            NativePoint { x: 3.75, y: 4.5 },
        ]
    );
    assert_eq!(native.metadata.len(), 8);
    assert_eq!(
        native.metadata.get(&NativeMetadataKey::Orientation),
        Some(&NativeMetadataValue::Integer(90))
    );
    assert_eq!(
        native.metadata.get(&NativeMetadataKey::ByteSegments),
        Some(&NativeMetadataValue::Binaries(vec![
            NativeBinary::from(vec![0x00, 0xff]),
            NativeBinary::from(vec![0x42]),
        ]))
    );
    assert_eq!(
        native
            .metadata
            .get(&NativeMetadataKey::ErrorCorrectionLevel),
        Some(&NativeMetadataValue::String("M".to_owned()))
    );
    assert_eq!(
        native
            .metadata
            .get(&NativeMetadataKey::StructuredAppendSequence),
        Some(&NativeMetadataValue::Integer(2))
    );
    assert_eq!(
        native
            .metadata
            .get(&NativeMetadataKey::StructuredAppendParity),
        Some(&NativeMetadataValue::Integer(7))
    );
    assert_eq!(
        native.metadata.get(&NativeMetadataKey::SymbologyIdentifier),
        Some(&NativeMetadataValue::String("]Q1".to_owned()))
    );
    assert_eq!(
        native.metadata.get(&NativeMetadataKey::IsInverted),
        Some(&NativeMetadataValue::Boolean(true))
    );
    assert_eq!(
        native.metadata.get(&NativeMetadataKey::IsMirrored),
        Some(&NativeMetadataValue::Boolean(false))
    );
}

#[test]
fn native_result_rejects_upstream_formats_outside_the_public_contract() {
    let upstream = RXingResult::new("aztec", vec![], vec![], BarcodeFormat::AZTEC);

    assert_eq!(
        NativeResult::try_from(upstream),
        Err(NativeError::InternalError)
    );
}
