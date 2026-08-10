use crate::atoms;
use crate::error::NativeError;
use crate::formats::NativeFormat;
use rustler::{Encoder, Env, NewBinary, Term};
use rxing::{RXingResult, RXingResultMetadataType, RXingResultMetadataValue};
use std::collections::HashMap;
use std::ops::Deref;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeBinary(Vec<u8>);

impl AsRef<[u8]> for NativeBinary {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl From<Vec<u8>> for NativeBinary {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl Encoder for NativeBinary {
    fn encode<'a>(&self, env: Env<'a>) -> Term<'a> {
        let mut binary = NewBinary::new(env, self.0.len());
        binary.as_mut_slice().copy_from_slice(&self.0);
        binary.into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum NativeMetadataKey {
    Orientation,
    ByteSegments,
    ErrorCorrectionLevel,
    StructuredAppendSequence,
    StructuredAppendParity,
    SymbologyIdentifier,
    IsInverted,
    IsMirrored,
}

impl Encoder for NativeMetadataKey {
    fn encode<'a>(&self, env: Env<'a>) -> Term<'a> {
        match self {
            Self::Orientation => atoms::orientation().encode(env),
            Self::ByteSegments => atoms::byte_segments().encode(env),
            Self::ErrorCorrectionLevel => atoms::error_correction_level().encode(env),
            Self::StructuredAppendSequence => atoms::structured_append_sequence().encode(env),
            Self::StructuredAppendParity => atoms::structured_append_parity().encode(env),
            Self::SymbologyIdentifier => atoms::symbology_identifier().encode(env),
            Self::IsInverted => atoms::is_inverted().encode(env),
            Self::IsMirrored => atoms::is_mirrored().encode(env),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeMetadataValue {
    Integer(i32),
    Binaries(Vec<NativeBinary>),
    String(String),
    Boolean(bool),
}

impl Encoder for NativeMetadataValue {
    fn encode<'a>(&self, env: Env<'a>) -> Term<'a> {
        match self {
            Self::Integer(value) => value.encode(env),
            Self::Binaries(value) => value.encode(env),
            Self::String(value) => value.encode(env),
            Self::Boolean(value) => value.encode(env),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct NativeMetadata(HashMap<NativeMetadataKey, NativeMetadataValue>);

impl Deref for NativeMetadata {
    type Target = HashMap<NativeMetadataKey, NativeMetadataValue>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Encoder for NativeMetadata {
    fn encode<'a>(&self, env: Env<'a>) -> Term<'a> {
        let (keys, values): (Vec<_>, Vec<_>) = self
            .0
            .iter()
            .map(|(key, value)| (key.encode(env), value.encode(env)))
            .unzip();

        match Term::map_from_term_arrays(env, &keys, &values) {
            Ok(map) => map,
            Err(_) => Term::map_new(env),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NativePoint {
    pub(crate) x: f64,
    pub(crate) y: f64,
}

impl Encoder for NativePoint {
    fn encode<'a>(&self, env: Env<'a>) -> Term<'a> {
        let keys = [atoms::x().encode(env), atoms::y().encode(env)];
        let values = [self.x.encode(env), self.y.encode(env)];

        encode_map(env, &keys, &values)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NativeResult {
    pub(crate) format: NativeFormat,
    pub(crate) text: Option<String>,
    pub(crate) raw_bytes: Option<NativeBinary>,
    pub(crate) points: Vec<NativePoint>,
    pub(crate) metadata: NativeMetadata,
}

impl Encoder for NativeResult {
    fn encode<'a>(&self, env: Env<'a>) -> Term<'a> {
        let keys = [
            atoms::format().encode(env),
            atoms::text().encode(env),
            atoms::raw_bytes().encode(env),
            atoms::points().encode(env),
            atoms::metadata().encode(env),
        ];
        let values = [
            self.format.encode(env),
            self.text.encode(env),
            self.raw_bytes.encode(env),
            self.points.encode(env),
            self.metadata.encode(env),
        ];

        encode_map(env, &keys, &values)
    }
}

impl TryFrom<RXingResult> for NativeResult {
    type Error = NativeError;

    fn try_from(result: RXingResult) -> Result<Self, Self::Error> {
        let format = NativeFormat::try_from(*result.getBarcodeFormat())
            .map_err(|_| NativeError::InternalError)?;
        let text = non_empty_string(result.getText());
        let raw_bytes = normalized_raw_bytes(&result);
        let points = result
            .getPoints()
            .iter()
            .map(|point| NativePoint {
                x: f64::from(point.x),
                y: f64::from(point.y),
            })
            .collect();
        let metadata = normalize_metadata(result.getRXingResultMetadata());

        Ok(Self {
            format,
            text,
            raw_bytes,
            points,
            metadata,
        })
    }
}

fn non_empty_string(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_owned())
}

fn non_empty_binary(value: &[u8]) -> Option<NativeBinary> {
    (!value.is_empty()).then(|| NativeBinary::from(value.to_vec()))
}

fn normalized_raw_bytes(result: &RXingResult) -> Option<NativeBinary> {
    if result.getRawBytes().is_empty() {
        return None;
    }

    if let Some(RXingResultMetadataValue::ByteSegments(segments)) = result
        .getRXingResultMetadata()
        .get(&RXingResultMetadataType::BYTE_SEGMENTS)
        && !segments.is_empty()
    {
        return Some(NativeBinary::from(
            segments.iter().flatten().copied().collect::<Vec<u8>>(),
        ));
    }

    non_empty_binary(result.getRawBytes())
}

fn normalize_metadata(metadata: &rxing::RXingResultMetaDataDictionary) -> NativeMetadata {
    let mut normalized = HashMap::new();

    for (key, value) in metadata {
        let entry = match (key, value) {
            (
                RXingResultMetadataType::ORIENTATION,
                RXingResultMetadataValue::Orientation(value),
            ) => Some((
                NativeMetadataKey::Orientation,
                NativeMetadataValue::Integer(*value),
            )),
            (
                RXingResultMetadataType::BYTE_SEGMENTS,
                RXingResultMetadataValue::ByteSegments(value),
            ) => Some((
                NativeMetadataKey::ByteSegments,
                NativeMetadataValue::Binaries(
                    value.iter().cloned().map(NativeBinary::from).collect(),
                ),
            )),
            (
                RXingResultMetadataType::ERROR_CORRECTION_LEVEL,
                RXingResultMetadataValue::ErrorCorrectionLevel(value),
            ) => Some((
                NativeMetadataKey::ErrorCorrectionLevel,
                NativeMetadataValue::String(value.clone()),
            )),
            (
                RXingResultMetadataType::STRUCTURED_APPEND_SEQUENCE,
                RXingResultMetadataValue::StructuredAppendSequence(value),
            ) => Some((
                NativeMetadataKey::StructuredAppendSequence,
                NativeMetadataValue::Integer(*value),
            )),
            (
                RXingResultMetadataType::STRUCTURED_APPEND_PARITY,
                RXingResultMetadataValue::StructuredAppendParity(value),
            ) => Some((
                NativeMetadataKey::StructuredAppendParity,
                NativeMetadataValue::Integer(*value),
            )),
            (
                RXingResultMetadataType::SYMBOLOGY_IDENTIFIER,
                RXingResultMetadataValue::SymbologyIdentifier(value),
            ) => Some((
                NativeMetadataKey::SymbologyIdentifier,
                NativeMetadataValue::String(value.clone()),
            )),
            (RXingResultMetadataType::IS_INVERTED, RXingResultMetadataValue::IsInverted(value)) => {
                Some((
                    NativeMetadataKey::IsInverted,
                    NativeMetadataValue::Boolean(*value),
                ))
            }
            (RXingResultMetadataType::IS_MIRRORED, RXingResultMetadataValue::IsMirrored(value)) => {
                Some((
                    NativeMetadataKey::IsMirrored,
                    NativeMetadataValue::Boolean(*value),
                ))
            }
            _ => None,
        };

        if let Some((key, value)) = entry {
            normalized.insert(key, value);
        }
    }

    NativeMetadata(normalized)
}

fn encode_map<'a>(env: Env<'a>, keys: &[Term<'a>], values: &[Term<'a>]) -> Term<'a> {
    match Term::map_from_term_arrays(env, keys, values) {
        Ok(map) => map,
        Err(_) => Term::map_new(env),
    }
}
