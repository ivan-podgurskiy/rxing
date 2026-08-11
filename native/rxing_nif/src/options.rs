use crate::error::{NativeError, NativeOptionKey};
use crate::formats::NativeFormat;
use rxing::{BarcodeFormat, DecodeHints};
use std::collections::HashSet;

#[derive(Debug, Clone, rustler::NifMap)]
pub(crate) struct RawOptions {
    pub(crate) formats: Vec<NativeFormat>,
    pub(crate) try_harder: bool,
    pub(crate) try_inverted: bool,
    pub(crate) max_results: u64,
    pub(crate) max_input_bytes: u64,
    pub(crate) max_width: u64,
    pub(crate) max_height: u64,
    pub(crate) max_pixels: u64,
    pub(crate) max_alloc_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeOptions {
    formats: HashSet<BarcodeFormat>,
    try_harder: bool,
    try_inverted: bool,
    pub(crate) max_results: usize,
    pub(crate) max_input_bytes: u64,
    pub(crate) max_width: u32,
    pub(crate) max_height: u32,
    pub(crate) max_pixels: u64,
    pub(crate) max_alloc_bytes: u64,
}

impl NativeOptions {
    pub(crate) fn decode_hints(&self) -> DecodeHints {
        DecodeHints {
            PossibleFormats: Some(self.formats.clone()),
            TryHarder: Some(self.try_harder),
            AlsoInverted: Some(self.try_inverted),
            ..DecodeHints::default()
        }
    }

    pub(crate) fn supports(&self, format: BarcodeFormat) -> bool {
        self.formats.contains(&format)
    }

    pub(crate) fn try_inverted(&self) -> bool {
        self.try_inverted
    }
}

impl TryFrom<RawOptions> for NativeOptions {
    type Error = NativeError;

    fn try_from(raw: RawOptions) -> Result<Self, Self::Error> {
        if raw.formats.is_empty() {
            return Err(NativeError::InvalidOption(NativeOptionKey::Formats));
        }

        let max_results = match raw.max_results {
            1..=256 => raw.max_results as usize,
            _ => return Err(NativeError::InvalidOption(NativeOptionKey::MaxResults)),
        };

        let max_width = positive_u32(raw.max_width, NativeOptionKey::MaxWidth)?;
        let max_height = positive_u32(raw.max_height, NativeOptionKey::MaxHeight)?;

        positive_u64(raw.max_input_bytes, NativeOptionKey::MaxInputBytes)?;
        positive_u64(raw.max_pixels, NativeOptionKey::MaxPixels)?;
        positive_u64(raw.max_alloc_bytes, NativeOptionKey::MaxAllocBytes)?;

        Ok(Self {
            formats: raw.formats.into_iter().map(BarcodeFormat::from).collect(),
            try_harder: raw.try_harder,
            try_inverted: raw.try_inverted,
            max_results,
            max_input_bytes: raw.max_input_bytes,
            max_width,
            max_height,
            max_pixels: raw.max_pixels,
            max_alloc_bytes: raw.max_alloc_bytes,
        })
    }
}

fn positive_u32(value: u64, key: NativeOptionKey) -> Result<u32, NativeError> {
    if value == 0 {
        return Err(NativeError::InvalidOption(key));
    }

    u32::try_from(value).map_err(|_| NativeError::InvalidOption(key))
}

fn positive_u64(value: u64, key: NativeOptionKey) -> Result<(), NativeError> {
    if value == 0 {
        Err(NativeError::InvalidOption(key))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{NativeError, NativeOptionKey};
    use crate::formats::NativeFormat;
    use rxing::BarcodeFormat;
    use std::collections::HashSet;

    fn raw_options() -> RawOptions {
        RawOptions {
            formats: vec![
                NativeFormat::QrCode,
                NativeFormat::DataMatrix,
                NativeFormat::Code128,
                NativeFormat::Ean13,
            ],
            try_harder: false,
            try_inverted: false,
            max_results: 32,
            max_input_bytes: 20 * 1024 * 1024,
            max_width: 10_000,
            max_height: 10_000,
            max_pixels: 40_000_000,
            max_alloc_bytes: 256 * 1024 * 1024,
        }
    }

    #[test]
    fn validates_options_and_builds_decode_hints() -> Result<(), NativeError> {
        let options = NativeOptions::try_from(raw_options())?;
        let hints = options.decode_hints();

        assert_eq!(options.max_results, 32);
        assert_eq!(options.max_input_bytes, 20 * 1024 * 1024);
        assert_eq!(options.max_width, 10_000);
        assert_eq!(options.max_height, 10_000);
        assert_eq!(options.max_pixels, 40_000_000);
        assert_eq!(options.max_alloc_bytes, 256 * 1024 * 1024);
        assert_eq!(hints.TryHarder, Some(false));
        assert_eq!(hints.AlsoInverted, Some(false));
        assert_eq!(
            hints.PossibleFormats,
            Some(HashSet::from([
                BarcodeFormat::QR_CODE,
                BarcodeFormat::DATA_MATRIX,
                BarcodeFormat::CODE_128,
                BarcodeFormat::EAN_13,
            ]))
        );

        Ok(())
    }

    #[test]
    fn rejects_empty_formats_and_invalid_result_bounds() {
        assert_eq!(
            NativeOptions::try_from(RawOptions {
                formats: vec![],
                ..raw_options()
            }),
            Err(NativeError::InvalidOption(NativeOptionKey::Formats))
        );

        for max_results in [0, 257] {
            assert_eq!(
                NativeOptions::try_from(RawOptions {
                    max_results,
                    ..raw_options()
                }),
                Err(NativeError::InvalidOption(NativeOptionKey::MaxResults))
            );
        }
    }

    #[test]
    fn rejects_invalid_u32_limits() {
        for (key, options) in [
            (
                NativeOptionKey::MaxWidth,
                RawOptions {
                    max_width: 0,
                    ..raw_options()
                },
            ),
            (
                NativeOptionKey::MaxWidth,
                RawOptions {
                    max_width: u64::from(u32::MAX) + 1,
                    ..raw_options()
                },
            ),
            (
                NativeOptionKey::MaxHeight,
                RawOptions {
                    max_height: 0,
                    ..raw_options()
                },
            ),
            (
                NativeOptionKey::MaxHeight,
                RawOptions {
                    max_height: u64::from(u32::MAX) + 1,
                    ..raw_options()
                },
            ),
        ] {
            assert_eq!(
                NativeOptions::try_from(options),
                Err(NativeError::InvalidOption(key))
            );
        }
    }

    #[test]
    fn rejects_zero_u64_limits() {
        for (key, options) in [
            (
                NativeOptionKey::MaxInputBytes,
                RawOptions {
                    max_input_bytes: 0,
                    ..raw_options()
                },
            ),
            (
                NativeOptionKey::MaxPixels,
                RawOptions {
                    max_pixels: 0,
                    ..raw_options()
                },
            ),
            (
                NativeOptionKey::MaxAllocBytes,
                RawOptions {
                    max_alloc_bytes: 0,
                    ..raw_options()
                },
            ),
        ] {
            assert_eq!(
                NativeOptions::try_from(options),
                Err(NativeError::InvalidOption(key))
            );
        }
    }
}
