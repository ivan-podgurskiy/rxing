mod error;
mod formats;
mod options;

mod atoms {
    rustler::atoms! {
        ok,
        internal_error,
        invalid_option,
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

use crate::error::{NativeError, NativeOptionKey};
use crate::options::{NativeOptions, RawOptions};
use rustler::{Binary, Term};

#[rustler::nif]
fn noop() -> rustler::Atom {
    atoms::ok()
}

#[rustler::nif(schedule = "DirtyCpu")]
fn decode<'a>(_binary: Binary<'a>, options: Term<'a>) -> Result<Vec<rustler::Atom>, NativeError> {
    let raw: RawOptions = options
        .decode()
        .map_err(|_| NativeError::InvalidOption(NativeOptionKey::Options))?;

    let options = NativeOptions::try_from(raw)?;
    let _hints = options.decode_hints();

    Err(NativeError::InternalError)
}

rustler::init!("Elixir.Rxing.Native");
