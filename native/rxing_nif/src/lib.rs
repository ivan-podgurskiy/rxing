mod decode;
mod error;
mod formats;
mod options;
mod result;

mod atoms {
    rustler::atoms! {
        ok,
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

use crate::error::{NativeError, NativeOptionKey};
use crate::options::{NativeOptions, RawOptions};
use crate::result::NativeResult;
use rustler::{Binary, Term};

#[rustler::nif]
fn noop() -> rustler::Atom {
    atoms::ok()
}

#[rustler::nif(schedule = "DirtyCpu")]
fn decode<'a>(binary: Binary<'a>, options: Term<'a>) -> Result<Vec<NativeResult>, NativeError> {
    let raw: RawOptions = options
        .decode()
        .map_err(|_| NativeError::InvalidOption(NativeOptionKey::Options))?;

    let options = NativeOptions::try_from(raw)?;
    let image = decode::inspect_and_decode(binary.as_slice(), &options)?;

    match decode::decode_first(image, &options)? {
        Some(result) => Ok(vec![NativeResult::try_from(result)?]),
        None => Ok(Vec::new()),
    }
}

rustler::init!("Elixir.Rxing.Native");
