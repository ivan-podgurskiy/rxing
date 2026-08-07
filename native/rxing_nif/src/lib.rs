mod decode;
mod error;
mod formats;
mod options;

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
fn decode<'a>(binary: Binary<'a>, options: Term<'a>) -> Result<Vec<rustler::Atom>, NativeError> {
    let raw: RawOptions = options
        .decode()
        .map_err(|_| NativeError::InvalidOption(NativeOptionKey::Options))?;

    let options = NativeOptions::try_from(raw)?;
    let _hints = options.decode_hints();
    let _image = decode::inspect_and_decode(binary.as_slice(), &options)?;

    Ok(Vec::new())
}

rustler::init!("Elixir.Rxing.Native");

#[cfg(test)]
mod tests {
    #[test]
    fn decode_runs_on_a_dirty_cpu_scheduler() {
        let source = include_str!("lib.rs");

        assert!(source.contains("#[rustler::nif(schedule = \"DirtyCpu\")]\nfn decode<'a>"));
    }
}
