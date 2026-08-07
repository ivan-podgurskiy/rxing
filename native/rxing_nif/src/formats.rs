use crate::atoms;
use rustler::{Atom, Decoder, Encoder, Env, Error, NifResult, Term};
use rxing::BarcodeFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum NativeFormat {
    QrCode,
    DataMatrix,
    Code128,
    Ean13,
}

impl<'a> Decoder<'a> for NativeFormat {
    fn decode(term: Term<'a>) -> NifResult<Self> {
        let atom = Atom::decode(term)?;

        if atom == atoms::qr_code() {
            Ok(Self::QrCode)
        } else if atom == atoms::data_matrix() {
            Ok(Self::DataMatrix)
        } else if atom == atoms::code_128() {
            Ok(Self::Code128)
        } else if atom == atoms::ean_13() {
            Ok(Self::Ean13)
        } else {
            Err(Error::BadArg)
        }
    }
}

impl Encoder for NativeFormat {
    fn encode<'a>(&self, env: Env<'a>) -> Term<'a> {
        match self {
            Self::QrCode => atoms::qr_code().encode(env),
            Self::DataMatrix => atoms::data_matrix().encode(env),
            Self::Code128 => atoms::code_128().encode(env),
            Self::Ean13 => atoms::ean_13().encode(env),
        }
    }
}

impl From<NativeFormat> for BarcodeFormat {
    fn from(format: NativeFormat) -> Self {
        match format {
            NativeFormat::QrCode => Self::QR_CODE,
            NativeFormat::DataMatrix => Self::DATA_MATRIX,
            NativeFormat::Code128 => Self::CODE_128,
            NativeFormat::Ean13 => Self::EAN_13,
        }
    }
}

impl TryFrom<BarcodeFormat> for NativeFormat {
    type Error = ();

    fn try_from(format: BarcodeFormat) -> Result<Self, Self::Error> {
        match format {
            BarcodeFormat::QR_CODE => Ok(Self::QrCode),
            BarcodeFormat::DATA_MATRIX => Ok(Self::DataMatrix),
            BarcodeFormat::CODE_128 => Ok(Self::Code128),
            BarcodeFormat::EAN_13 => Ok(Self::Ean13),
            _ => Err(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rxing::BarcodeFormat;

    #[test]
    fn maps_every_supported_format_in_both_directions() {
        let cases = [
            (NativeFormat::QrCode, BarcodeFormat::QR_CODE),
            (NativeFormat::DataMatrix, BarcodeFormat::DATA_MATRIX),
            (NativeFormat::Code128, BarcodeFormat::CODE_128),
            (NativeFormat::Ean13, BarcodeFormat::EAN_13),
        ];

        for (native, rxing) in cases {
            assert_eq!(BarcodeFormat::from(native), rxing);
            assert_eq!(NativeFormat::try_from(rxing), Ok(native));
        }
    }

    #[test]
    fn rejects_formats_outside_the_public_contract() {
        assert_eq!(NativeFormat::try_from(BarcodeFormat::AZTEC), Err(()));
    }
}
