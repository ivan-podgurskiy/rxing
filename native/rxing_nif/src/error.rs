use crate::atoms;
use rustler::{Atom, Encoder, Env, Term};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeOptionKey {
    Options,
    Formats,
    MaxResults,
    MaxInputBytes,
    MaxWidth,
    MaxHeight,
    MaxPixels,
    MaxAllocBytes,
}

impl NativeOptionKey {
    fn atom(self) -> Atom {
        match self {
            Self::Options => atoms::options(),
            Self::Formats => atoms::formats(),
            Self::MaxResults => atoms::max_results(),
            Self::MaxInputBytes => atoms::max_input_bytes(),
            Self::MaxWidth => atoms::max_width(),
            Self::MaxHeight => atoms::max_height(),
            Self::MaxPixels => atoms::max_pixels(),
            Self::MaxAllocBytes => atoms::max_alloc_bytes(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NativeError {
    InvalidOption(NativeOptionKey),
    InternalError,
}

impl Encoder for NativeError {
    fn encode<'a>(&self, env: Env<'a>) -> Term<'a> {
        match self {
            Self::InvalidOption(key) => (atoms::invalid_option(), key.atom()).encode(env),
            Self::InternalError => atoms::internal_error().encode(env),
        }
    }
}
