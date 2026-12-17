//! Deterministic CBOR subset (RFC 8949 §4.2 core deterministic encoding).
//!
//! Only the types NAYR needs are accepted, and every value must re-encode to
//! exactly the bytes it was decoded from. That single rule rejects
//! non-canonical encodings, indefinite lengths, tags, floats and duplicate map
//! keys, which removes a class of parser-differential attacks (spec §11).

use nayr_core::{err, ErrorCode, NayrResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Uint(u64),
    Bytes(Vec<u8>),
    Text(String),
    Array(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Bool(bool),
    Null,
}

fn head(out: &mut Vec<u8>, major: u8, arg: u64) {
    let m = major << 5;
    if arg < 24 {
        out.push(m | arg as u8);
    } else if arg <= 0xFF {
        out.push(m | 24);
        out.push(arg as u8);
    } else if arg <= 0xFFFF {
        out.push(m | 25);
        out.extend_from_slice(&(arg as u16).to_be_bytes());
    } else if arg <= 0xFFFF_FFFF {
        out.push(m | 26);
        out.extend_from_slice(&(arg as u32).to_be_bytes());
    } else {
        out.push(m | 27);
        out.extend_from_slice(&arg.to_be_bytes());
    }
}

impl Value {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode_into(&mut out);
        out
    }

    pub fn encode_into(&self, out: &mut Vec<u8>) {
        match self {
            Value::Uint(v) => head(out, 0, *v),
            Value::Bytes(b) => {
                head(out, 2, b.len() as u64);
                out.extend_from_slice(b);
            }
            Value::Text(t) => {
                head(out, 3, t.len() as u64);
                out.extend_from_slice(t.as_bytes());
            }
            Value::Array(items) => {
                head(out, 4, items.len() as u64);
                for i in items {
                    i.encode_into(out);
                }
            }
            Value::Map(pairs) => {
                head(out, 5, pairs.len() as u64);
                let mut encoded: Vec<(Vec<u8>, &Value)> = pairs.iter().map(|(k, v)| (k.encode(), v)).collect();
                encoded.sort_by(|a, b| a.0.cmp(&b.0));
                for (k, v) in encoded {
                    out.extend_from_slice(&k);
                    v.encode_into(out);
                }
            }
            Value::Bool(b) => out.push(if *b { 0xF5 } else { 0xF4 }),
            Value::Null => out.push(0xF6),
        }
    }

    pub fn as_uint(&self) -> Option<u64> {
        match self {
            Value::Uint(v) => Some(*v),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match self {
            Value::Bytes(b) => Some(b),
            _ => None,
        }
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Uint(_) => "uint",
            Value::Bytes(_) => "bytes",
            Value::Text(_) => "text",
            Value::Array(_) => "array",
            Value::Map(_) => "map",
            Value::Bool(_) => "bool",
            Value::Null => "null",
        }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    max_depth: u8,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> NayrResult<&'a [u8]> {
        if n > self.data.len() || self.pos + n > self.data.len() {
            return err(ErrorCode::CborError, "truncated CBOR item");
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }

    fn item(&mut self, depth: u8) -> NayrResult<Value> {
        if depth > self.max_depth {
            return err(ErrorCode::CborError, "CBOR nesting deeper than limit");
        }
        let initial = self.take(1)?[0];
        let major = initial >> 5;
        let info = initial & 0x1F;
        if info == 0x1F {
            return err(ErrorCode::CborError, "indefinite length is not deterministic");
        }
        let arg: u64 = match info {
            0..=23 => info as u64,
            24 => self.take(1)?[0] as u64,
            25 => {
                let b = self.take(2)?;
                u16::from_be_bytes([b[0], b[1]]) as u64
            }
            26 => {
                let b = self.take(4)?;
                u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as u64
            }
            27 => {
                let b = self.take(8)?;
                u64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
            }
            _ => return err(ErrorCode::CborError, "reserved additional information"),
        };
        match major {
            0 => Ok(Value::Uint(arg)),
            2 => {
                if arg > (1 << 26) {
                    return err(ErrorCode::CborError, "byte string too large");
                }
                Ok(Value::Bytes(self.take(arg as usize)?.to_vec()))
            }
            3 => {
                if arg > (1 << 26) {
                    return err(ErrorCode::CborError, "text string too large");
                }
                let raw = self.take(arg as usize)?;
                match std::str::from_utf8(raw) {
                    Ok(s) => Ok(Value::Text(s.to_string())),
                    Err(_) => err(ErrorCode::CborError, "invalid UTF-8 in text string"),
                }
            }
            4 => {
                if arg > (1 << 20) {
                    return err(ErrorCode::CborError, "array too large");
                }
                let mut items = Vec::with_capacity((arg as usize).min(64));
                for _ in 0..arg {
                    items.push(self.item(depth + 1)?);
                }
                Ok(Value::Array(items))
            }
            5 => {
                if arg > (1 << 20) {
                    return err(ErrorCode::CborError, "map too large");
                }
                let mut pairs = Vec::with_capacity((arg as usize).min(64));
                for _ in 0..arg {
                    let k = self.item(depth + 1)?;
                    let v = self.item(depth + 1)?;
                    pairs.push((k, v));
                }
                Ok(Value::Map(pairs))
            }
            1 => err(ErrorCode::CborError, "negative integers are not used by NAYR"),
            6 => err(ErrorCode::CborError, "CBOR tags are not allowed"),
            7 => match info {
                20 => Ok(Value::Bool(false)),
                21 => Ok(Value::Bool(true)),
                22 => Ok(Value::Null),
                _ => err(ErrorCode::CborError, "unsupported simple/float value"),
            },
            _ => err(ErrorCode::CborError, "unsupported major type"),
        }
    }
}

/// Decode one deterministic CBOR item; the whole input must be consumed and
/// must re-encode to the same bytes.
pub fn decode_strict(data: &[u8], max_depth: u8) -> NayrResult<Value> {
    let mut r = Reader { data, pos: 0, max_depth };
    let v = r.item(0)?;
    if r.pos != data.len() {
        return err(ErrorCode::CborError, "trailing bytes after CBOR item");
    }
    if v.encode() != data {
        return err(ErrorCode::CborError, "non-deterministic CBOR encoding (re-encode differs)");
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_integers() {
        assert_eq!(Value::Uint(0).encode(), vec![0x00]);
        assert_eq!(Value::Uint(23).encode(), vec![0x17]);
        assert_eq!(Value::Uint(24).encode(), vec![0x18, 0x18]);
        assert_eq!(Value::Uint(255).encode(), vec![0x18, 0xFF]);
        assert_eq!(Value::Uint(256).encode(), vec![0x19, 0x01, 0x00]);
        assert_eq!(Value::Uint(65536).encode(), vec![0x1A, 0x00, 0x01, 0x00, 0x00]);
    }

    #[test]
    fn map_keys_are_sorted() {
        let m = Value::Map(vec![
            (Value::Uint(7), Value::Uint(1)),
            (Value::Uint(1), Value::Uint(2)),
            (Value::Uint(3), Value::Uint(3)),
        ]);
        let enc = m.encode();
        assert_eq!(enc, vec![0xA3, 0x01, 0x02, 0x03, 0x03, 0x07, 0x01]);
        // decoding returns the map in canonical key order, and re-encoding it
        // must reproduce the exact input bytes.
        let back = decode_strict(&enc, 8).unwrap();
        assert_eq!(back.encode(), enc);
        assert_eq!(
            back,
            Value::Map(vec![
                (Value::Uint(1), Value::Uint(2)),
                (Value::Uint(3), Value::Uint(3)),
                (Value::Uint(7), Value::Uint(1)),
            ])
        );
    }

    #[test]
    fn rejects_non_deterministic_and_unsupported() {
        assert_eq!(decode_strict(&[0x18, 0x17], 8).unwrap_err().code, ErrorCode::CborError);
        assert!(decode_strict(&[0x9F, 0xFF], 8).is_err());
        assert!(decode_strict(&[0xC0, 0x00], 8).is_err());
        assert!(decode_strict(&[0x00, 0x00], 8).is_err());
        assert!(decode_strict(&[0x19, 0x01], 8).is_err());
        let deep = Value::Array(vec![Value::Array(vec![Value::Array(vec![Value::Uint(1)])])]);
        assert!(decode_strict(&deep.encode(), 2).is_err());
        assert!(decode_strict(&deep.encode(), 3).is_ok());
    }
}
