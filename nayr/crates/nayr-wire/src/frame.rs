//! Whole-frame encoding and parsing: header + body + Frame CRC32C.

use crate::crc32c::crc32c;
use crate::header::{FrameHeader, HEADER_LEN, MIN_FRAME_LEN, TRAILER_LEN};
use nayr_core::{err, ErrorCode, Limits, NayrResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub header: FrameHeader,
    pub body: Vec<u8>,
}

impl Frame {
    /// Build a frame and derive the length fields from the body, so a caller
    /// cannot declare a fragment length that disagrees with the bytes sent.
    pub fn new(mut header: FrameHeader, body: Vec<u8>) -> Frame {
        header.fragment_length = body.len() as u32;
        Frame { header, body }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut h = self.header.clone();
        h.fragment_length = self.body.len() as u32;
        let hb = h.encode();
        let mut out = Vec::with_capacity(HEADER_LEN + self.body.len() + TRAILER_LEN);
        out.extend_from_slice(&hb);
        out.extend_from_slice(&self.body);
        let crc = crc32c(&out);
        out.extend_from_slice(&crc.to_be_bytes());
        out
    }

    /// Parse and fully validate one frame. Rejects truncated input, trailing
    /// bytes, bad header fields and both CRC mismatches.
    pub fn parse(bytes: &[u8], limits: &Limits) -> NayrResult<Frame> {
        if bytes.len() < MIN_FRAME_LEN {
            return err(
                ErrorCode::TruncatedFrame,
                format!("frame needs at least {} bytes, got {}", MIN_FRAME_LEN, bytes.len()),
            );
        }
        let header = FrameHeader::decode_raw(bytes)?;
        let expected = HEADER_LEN + header.fragment_length as usize + TRAILER_LEN;
        if bytes.len() < expected {
            return err(
                ErrorCode::TruncatedFrame,
                format!(
                    "frame declares {} body bytes (needs {} total), got {}",
                    header.fragment_length,
                    expected,
                    bytes.len()
                ),
            );
        }
        if bytes.len() > expected {
            return err(
                ErrorCode::FragmentLengthMismatch,
                format!("{} trailing bytes after frame", bytes.len() - expected),
            );
        }
        header.validate(bytes, limits)?;
        let stored = u32::from_be_bytes([
            bytes[expected - 4],
            bytes[expected - 3],
            bytes[expected - 2],
            bytes[expected - 1],
        ]);
        let computed = crc32c(&bytes[..expected - 4]);
        if stored != computed {
            return err(
                ErrorCode::FrameCrcMismatch,
                format!("frame CRC32C stored 0x{:08X}, computed 0x{:08X}", stored, computed),
            );
        }
        let body = bytes[HEADER_LEN..expected - TRAILER_LEN].to_vec();
        Ok(Frame { header, body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{flags, MessageType};

    fn sid() -> [u8; 16] {
        [0xA5; 16]
    }

    #[test]
    fn roundtrip_and_layout() {
        let body = b"hello nayr".to_vec();
        let h = FrameHeader::new(MessageType::Data, sid(), 1, 0, 1, 0, body.len() as u32);
        let f = Frame::new(h, body.clone());
        let bytes = f.encode();
        assert_eq!(bytes.len(), 48 + body.len() + 4);
        let back = Frame::parse(&bytes, &Limits::default()).unwrap();
        assert_eq!(back.body, body);
        assert_eq!(back.header.fragment_length as usize, body.len());
    }

    #[test]
    fn rejects_truncation_and_trailing() {
        let body = vec![7u8; 20];
        let h = FrameHeader::new(MessageType::Data, sid(), 1, 0, 1, 0, 20);
        let bytes = Frame::new(h, body).encode();

        for cut in [0usize, 1, 47, 48, 49, bytes.len() - 1] {
            assert_eq!(
                Frame::parse(&bytes[..cut], &Limits::default()).unwrap_err().code,
                ErrorCode::TruncatedFrame,
                "cut at {}",
                cut
            );
        }
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(
            Frame::parse(&longer, &Limits::default()).unwrap_err().code,
            ErrorCode::FragmentLengthMismatch
        );
    }

    #[test]
    fn rejects_body_and_header_corruption() {
        let body = vec![3u8; 16];
        let h = FrameHeader::new(MessageType::Data, sid(), 9, 0, 1, 0, 16);
        let bytes = Frame::new(h, body).encode();

        let mut bad_body = bytes.clone();
        bad_body[50] ^= 0x40;
        assert_eq!(
            Frame::parse(&bad_body, &Limits::default()).unwrap_err().code,
            ErrorCode::FrameCrcMismatch
        );

        let mut bad_header = bytes.clone();
        bad_header[30] ^= 0x01;
        assert_eq!(
            Frame::parse(&bad_header, &Limits::default()).unwrap_err().code,
            ErrorCode::HeaderCrcMismatch
        );
    }

    #[test]
    fn flags_are_validated() {
        let body = vec![0u8; 4];
        let mut h = FrameHeader::new(MessageType::Data, sid(), 1, 0, 1, 0, 4);
        h.flags = flags::FINAL;
        let ok = Frame::new(h.clone(), body.clone()).encode();
        assert!(Frame::parse(&ok, &Limits::default()).is_ok());

        h.flags = 0x80;
        let bad = Frame::new(h, body).encode();
        assert_eq!(
            Frame::parse(&bad, &Limits::default()).unwrap_err().code,
            ErrorCode::BadReservedField
        );
    }
}
