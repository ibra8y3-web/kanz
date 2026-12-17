//! NAYR content model (spec §7.4).
//!
//! A message body is a deterministic CBOR map describing what the bytes are,
//! how they are packed, and how to check them:
//!
//! | key | field          | type  | value                            |
//! |-----|----------------|-------|----------------------------------|
//! | 1   | content type   | uint  | 1 text, 2 binary, 3 JSON, 4 file |
//! | 2   | model version  | uint  | 1                                |
//! | 3   | compression    | uint  | 0 none (only 0 implemented)      |
//! | 4   | protection     | uint  | 0 none (only 0 implemented)      |
//! | 5   | payload length | uint  | bytes in key 6                   |
//! | 6   | payload        | bytes | the content itself               |
//! | 7   | SHA-256        | bytes | 32-byte digest of the payload    |
//!
//! JSON is never the binary transport; a JSON view is an SDK convenience only.

use crate::cbor::{decode_strict, Value};
use crate::sha256::{hex, sha256, Sha256};
use nayr_core::{err, ErrorCode, NayrError, NayrResult, Limits};

pub const CONTENT_MODEL_VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentType {
    Text = 1,
    Binary = 2,
    Json = 3,
    File = 4,
    /// A link: URI or URL, UTF-8.
    Uri = 5,
    /// A contact card, vCard 3.0 or 4.0, UTF-8.
    VCard = 6,
    /// A ticket or pass payload (the application decides the schema).
    Ticket = 7,
}

impl ContentType {
    pub fn from_u8(v: u8) -> Option<ContentType> {
        match v {
            1 => Some(ContentType::Text),
            2 => Some(ContentType::Binary),
            3 => Some(ContentType::Json),
            4 => Some(ContentType::File),
            5 => Some(ContentType::Uri),
            6 => Some(ContentType::VCard),
            7 => Some(ContentType::Ticket),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ContentType::Text => "text",
            ContentType::Binary => "binary",
            ContentType::Json => "json",
            ContentType::File => "file",
            ContentType::Uri => "uri",
            ContentType::VCard => "vcard",
            ContentType::Ticket => "ticket",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentModel {
    pub content_type: ContentType,
    pub compression: u8,
    pub protection: u8,
    pub payload: Vec<u8>,
    pub payload_sha256: [u8; 32],
    /// Optional human label the sender attached ("Boarding pass", "Ahmed's
    /// contact card"). Free-form UTF-8 bytes, not interpreted by the engine.
    /// Absent from the encoded model when `None`, so existing frames are
    /// byte-identical.
    pub label: Option<Vec<u8>>,
}

/// Safe preview shown to a user before any content is opened or saved
/// (spec §11.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentPreview {
    pub content_type: ContentType,
    pub length: usize,
    pub sha256_hex: String,
    pub text_preview: Option<String>,
}

impl ContentModel {
    pub fn new(content_type: ContentType, payload: Vec<u8>) -> Self {
        let hash = sha256(&payload);
        ContentModel { content_type, compression: 0, protection: 0, payload, payload_sha256: hash, label: None }
    }

    pub fn from_text(text: &str) -> Self {
        ContentModel::new(ContentType::Text, text.as_bytes().to_vec())
    }

    pub fn from_json(json: &str) -> NayrResult<Self> {
        let t = json.trim();
        let ok = (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']'));
        if !ok {
            return err(ErrorCode::InvalidContentModel, "declared JSON body is not an object or array");
        }
        Ok(ContentModel::new(ContentType::Json, json.as_bytes().to_vec()))
    }

    /// Attach a label. Returns the model so calls can chain.
    pub fn with_label(mut self, label: impl Into<Vec<u8>>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut pairs = vec![
            (Value::Uint(1), Value::Uint(self.content_type as u64)),
            (Value::Uint(2), Value::Uint(CONTENT_MODEL_VERSION as u64)),
            (Value::Uint(3), Value::Uint(self.compression as u64)),
            (Value::Uint(4), Value::Uint(self.protection as u64)),
            (Value::Uint(5), Value::Uint(self.payload.len() as u64)),
            (Value::Uint(6), Value::Bytes(self.payload.clone())),
            (Value::Uint(7), Value::Bytes(self.payload_sha256.to_vec())),
        ];
        if let Some(label) = &self.label {
            pairs.push((Value::Uint(8), Value::Bytes(label.clone())));
        }
        Value::Map(pairs).encode()
    }

    pub fn decode(data: &[u8], limits: &Limits) -> NayrResult<ContentModel> {
        let v = decode_strict(data, limits.max_cbor_depth)?;
        let pairs = match v {
            Value::Map(p) => p,
            other => {
                return err(
                    ErrorCode::InvalidContentModel,
                    format!("content model must be a map, got {}", other.type_name()),
                )
            }
        };
        let mut ct: Option<u64> = None;
        let mut version: Option<u64> = None;
        let mut compression: Option<u64> = None;
        let mut protection: Option<u64> = None;
        let mut declared_len: Option<u64> = None;
        let mut payload: Option<Vec<u8>> = None;
        let mut hash: Option<Vec<u8>> = None;
        let mut label: Option<Vec<u8>> = None;

        for (k, val) in pairs {
            let key = match k {
                Value::Uint(n) => n,
                other => {
                    return err(
                        ErrorCode::InvalidContentModel,
                        format!("content model keys must be uints, got {}", other.type_name()),
                    )
                }
            };
            match key {
                1 => ct = Some(val.as_uint().ok_or_else(|| bad("content type must be a uint"))?),
                2 => version = Some(val.as_uint().ok_or_else(|| bad("model version must be a uint"))?),
                3 => compression = Some(val.as_uint().ok_or_else(|| bad("compression must be a uint"))?),
                4 => protection = Some(val.as_uint().ok_or_else(|| bad("protection must be a uint"))?),
                5 => declared_len = Some(val.as_uint().ok_or_else(|| bad("length must be a uint"))?),
                6 => {
                    payload = Some(val.as_bytes().ok_or_else(|| bad("payload must be a byte string"))?.to_vec())
                }
                7 => hash = Some(val.as_bytes().ok_or_else(|| bad("SHA-256 must be a byte string"))?.to_vec()),
                8 => label = Some(val.as_bytes().ok_or_else(|| bad("label must be a byte string"))?.to_vec()),
                _ => return err(ErrorCode::InvalidContentModel, format!("unknown content model key {}", key)),
            }
        }

        let ct = ct.ok_or_else(|| bad("missing content type"))?;
        let version = version.ok_or_else(|| bad("missing model version"))?;
        let compression = compression.ok_or_else(|| bad("missing compression field"))?;
        let protection = protection.ok_or_else(|| bad("missing protection field"))?;
        let declared_len = declared_len.ok_or_else(|| bad("missing payload length"))?;
        let payload = payload.ok_or_else(|| bad("missing payload"))?;
        let hash = hash.ok_or_else(|| bad("missing SHA-256"))?;

        if version != CONTENT_MODEL_VERSION as u64 {
            return err(
                ErrorCode::UnsupportedVersion,
                format!("content model version {} is not supported (this build: {})", version, CONTENT_MODEL_VERSION),
            );
        }
        let content_type = match ContentType::from_u8(ct as u8) {
            Some(t) => t,
            None => return err(ErrorCode::UnsupportedContentType, format!("content type {} is not defined", ct)),
        };
        if compression != 0 {
            return err(
                ErrorCode::UnsupportedCompression,
                format!("compression mode {} is declared but not implemented in this build", compression),
            );
        }
        if protection != 0 {
            return err(
                ErrorCode::NotImplemented,
                format!("protection mode {} requires the security engine (phase F)", protection),
            );
        }
        if payload.len() > limits.max_message_bytes {
            return err(
                ErrorCode::MessageTooLarge,
                format!("payload {} bytes exceeds limit {}", payload.len(), limits.max_message_bytes),
            );
        }
        if declared_len != payload.len() as u64 {
            return err(
                ErrorCode::ContentLengthMismatch,
                format!("declared length {} != payload length {}", declared_len, payload.len()),
            );
        }
        if hash.len() != 32 {
            return err(ErrorCode::InvalidContentModel, "SHA-256 field must be 32 bytes");
        }
        let mut expect = [0u8; 32];
        expect.copy_from_slice(&hash);
        if sha256(&payload) != expect {
            return err(ErrorCode::HashMismatch, "payload SHA-256 does not match the content model");
        }
        if (content_type == ContentType::Text || content_type == ContentType::Json)
            && std::str::from_utf8(&payload).is_err()
        {
            return err(ErrorCode::InvalidContentModel, "text/JSON content is not valid UTF-8");
        }

        Ok(ContentModel {
            label,
            content_type,
            compression: compression as u8,
            protection: protection as u8,
            payload,
            payload_sha256: expect,
        })
    }

    pub fn preview(&self) -> ContentPreview {
        let text_preview = match self.content_type {
            ContentType::Text | ContentType::Json => {
                let s = String::from_utf8_lossy(&self.payload);
                Some(s.chars().take(120).collect())
            }
            _ => None,
        };
        ContentPreview {
            content_type: self.content_type,
            length: self.payload.len(),
            sha256_hex: hex(&self.payload_sha256),
            text_preview,
        }
    }

    pub fn hash_of(data: &[u8]) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(data);
        h.finish()
    }
}

fn bad(msg: &str) -> NayrError {
    NayrError::new(ErrorCode::InvalidContentModel, msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_roundtrip() {
        let m = ContentModel::from_text("مرحبا NAYR");
        let bytes = m.encode();
        let back = ContentModel::decode(&bytes, &Limits::default()).unwrap();
        assert_eq!(back, m);
        assert_eq!(back.payload, "مرحبا NAYR".as_bytes());
    }

    #[test]
    fn binary_roundtrip_all_lengths() {
        for len in [0usize, 1, 2, 23, 24, 255, 256, 1000] {
            let payload: Vec<u8> = (0..len).map(|i| (i * 31 % 256) as u8).collect();
            let m = ContentModel::new(ContentType::Binary, payload.clone());
            let back = ContentModel::decode(&m.encode(), &Limits::default()).unwrap();
            assert_eq!(back.payload, payload);
        }
    }

    #[test]
    fn tampered_payload_is_rejected() {
        let m = ContentModel::from_text("integrity matters");
        let mut bytes = m.encode();
        let idx = bytes.len() - 45;
        bytes[idx] ^= 0x01;
        let e = ContentModel::decode(&bytes, &Limits::default()).unwrap_err();
        assert!(
            e.code == ErrorCode::HashMismatch
                || e.code == ErrorCode::CborError
                || e.code == ErrorCode::InvalidContentModel,
            "unexpected error {}",
            e
        );
    }

    #[test]
    fn wrong_version_and_mode_rejected() {
        let m = ContentModel::from_text("x");
        let map = match decode_strict(&m.encode(), 8).unwrap() {
            Value::Map(p) => p,
            _ => panic!("expected map"),
        };
        let mut v2 = map.clone();
        for (k, v) in v2.iter_mut() {
            if *k == Value::Uint(2) {
                *v = Value::Uint(2);
            }
        }
        assert_eq!(
            ContentModel::decode(&Value::Map(v2).encode(), &Limits::default()).unwrap_err().code,
            ErrorCode::UnsupportedVersion
        );
        let mut v3 = map.clone();
        for (k, v) in v3.iter_mut() {
            if *k == Value::Uint(3) {
                *v = Value::Uint(1);
            }
        }
        assert_eq!(
            ContentModel::decode(&Value::Map(v3).encode(), &Limits::default()).unwrap_err().code,
            ErrorCode::UnsupportedCompression
        );
        let mut v4 = map.clone();
        for (k, v) in v4.iter_mut() {
            if *k == Value::Uint(4) {
                *v = Value::Uint(1);
            }
        }
        assert_eq!(
            ContentModel::decode(&Value::Map(v4).encode(), &Limits::default()).unwrap_err().code,
            ErrorCode::NotImplemented
        );
    }

    #[test]
    fn length_mismatch_rejected() {
        let m = ContentModel::from_text("abc");
        let mut map = match decode_strict(&m.encode(), 8).unwrap() {
            Value::Map(p) => p,
            _ => panic!("expected map"),
        };
        for (k, v) in map.iter_mut() {
            if *k == Value::Uint(5) {
                *v = Value::Uint(99);
            }
        }
        assert_eq!(
            ContentModel::decode(&Value::Map(map).encode(), &Limits::default()).unwrap_err().code,
            ErrorCode::ContentLengthMismatch
        );
    }

    #[test]
    fn preview_truncates_text() {
        let long = "a".repeat(500);
        let m = ContentModel::from_text(&long);
        let p = m.preview();
        assert_eq!(p.length, 500);
        assert_eq!(p.text_preview.unwrap().chars().count(), 120);
    }
}
