//! The NAYR/1 binary frame header (spec §7.2).
//!
//! Fixed 48 bytes, all multi-byte integer fields big-endian:
//!
//! ```text
//! offset size field
//! 0      4    magic "NAYR"
//! 4      1    major version
//! 5      1    minor version
//! 6      2    header length (=48)
//! 8      1    message type
//! 9      1    flags
//! 10     2    reserved (must be 0)
//! 12     16   session id
//! 28     4    sequence
//! 32     2    frame index
//! 34     2    frame count
//! 36     4    fragment length
//! 40     4    total message length
//! 44     4    header CRC32C over bytes 0..44
//! ```
//!
//! After the header: `fragment_length` body bytes, then a 4-byte Frame CRC32C
//! computed over the 48 header bytes plus the body.

use crate::crc32c::crc32c;
use crate::types::{self, MessageType};
use nayr_core::{err, ErrorCode, Limits, NayrResult, ProtocolVersion};

pub const MAGIC: [u8; 4] = *b"NAYR";
pub const HEADER_LEN: usize = 48;
pub const TRAILER_LEN: usize = 4;
pub const MIN_FRAME_LEN: usize = HEADER_LEN + TRAILER_LEN;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameHeader {
    pub version: ProtocolVersion,
    pub message_type: MessageType,
    pub flags: u8,
    pub session_id: [u8; 16],
    pub sequence: u32,
    pub frame_index: u16,
    pub frame_count: u16,
    pub fragment_length: u32,
    pub total_message_length: u32,
}

impl FrameHeader {
    pub fn new(
        message_type: MessageType,
        session_id: [u8; 16],
        sequence: u32,
        frame_index: u16,
        frame_count: u16,
        fragment_length: u32,
        total_message_length: u32,
    ) -> Self {
        FrameHeader {
            version: ProtocolVersion::current(),
            message_type,
            flags: 0,
            session_id,
            sequence,
            frame_index,
            frame_count,
            fragment_length,
            total_message_length,
        }
    }

    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let mut b = [0u8; HEADER_LEN];
        b[0..4].copy_from_slice(&MAGIC);
        b[4] = self.version.major;
        b[5] = self.version.minor;
        b[6..8].copy_from_slice(&(HEADER_LEN as u16).to_be_bytes());
        b[8] = self.message_type as u8;
        b[9] = self.flags;
        b[10..12].copy_from_slice(&0u16.to_be_bytes());
        b[12..28].copy_from_slice(&self.session_id);
        b[28..32].copy_from_slice(&self.sequence.to_be_bytes());
        b[32..34].copy_from_slice(&self.frame_index.to_be_bytes());
        b[34..36].copy_from_slice(&self.frame_count.to_be_bytes());
        b[36..40].copy_from_slice(&self.fragment_length.to_be_bytes());
        b[40..44].copy_from_slice(&self.total_message_length.to_be_bytes());
        let crc = crc32c(&b[0..44]);
        b[44..48].copy_from_slice(&crc.to_be_bytes());
        b
    }

    /// Structural decode: reads every field without judging compatibility, so
    /// tools can inspect a foreign or future frame. `validate` applies the
    /// protocol rules.
    pub fn decode_raw(bytes: &[u8]) -> NayrResult<FrameHeader> {
        if bytes.len() < HEADER_LEN {
            return err(ErrorCode::TruncatedFrame, format!("need {} header bytes, got {}", HEADER_LEN, bytes.len()));
        }
        if bytes[0..4] != MAGIC {
            return err(
                ErrorCode::BadMagic,
                format!("magic is {:02X?}, expected {:02X?}", &bytes[0..4], MAGIC),
            );
        }
        let header_len = u16::from_be_bytes([bytes[6], bytes[7]]);
        if header_len as usize != HEADER_LEN {
            return err(
                ErrorCode::BadHeaderLength,
                format!("header length field is {}, this build implements {}", header_len, HEADER_LEN),
            );
        }
        let msg_type = match MessageType::from_u8(bytes[8]) {
            Some(t) => t,
            None => return err(ErrorCode::UnknownMessageType, format!("message type {} is not defined", bytes[8])),
        };
        let mut session_id = [0u8; 16];
        session_id.copy_from_slice(&bytes[12..28]);
        Ok(FrameHeader {
            version: ProtocolVersion::new(bytes[4], bytes[5]),
            message_type: msg_type,
            flags: bytes[9],
            session_id,
            sequence: u32::from_be_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]),
            frame_index: u16::from_be_bytes([bytes[32], bytes[33]]),
            frame_count: u16::from_be_bytes([bytes[34], bytes[35]]),
            fragment_length: u32::from_be_bytes([bytes[36], bytes[37], bytes[38], bytes[39]]),
            total_message_length: u32::from_be_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]),
        })
    }

    /// Full protocol validation in a fixed order, so the reported error code is
    /// deterministic (needed for the compatibility test vectors).
    pub fn validate(&self, bytes: &[u8], limits: &Limits) -> NayrResult<()> {
        self.version.check()?;
        let reserved = u16::from_be_bytes([bytes[10], bytes[11]]);
        if reserved != 0 {
            return err(ErrorCode::BadReservedField, format!("reserved header field is {}, must be 0", reserved));
        }
        types::validate_flags(self.flags)?;
        if self.frame_count == 0 {
            return err(ErrorCode::InvalidFrameCount, "frame count must be greater than zero");
        }
        if self.frame_count > limits.max_frames {
            return err(
                ErrorCode::InvalidFrameCount,
                format!("frame count {} exceeds limit {}", self.frame_count, limits.max_frames),
            );
        }
        if self.frame_index >= self.frame_count {
            return err(
                ErrorCode::FrameIndexOutOfRange,
                format!("frame index {} >= frame count {}", self.frame_index, self.frame_count),
            );
        }
        if self.fragment_length as usize > limits.max_fragment_bytes {
            return err(
                ErrorCode::FragmentLengthMismatch,
                format!("fragment length {} exceeds limit {}", self.fragment_length, limits.max_fragment_bytes),
            );
        }
        if self.total_message_length as usize > limits.max_message_bytes {
            return err(
                ErrorCode::MessageTooLarge,
                format!(
                    "total message length {} exceeds limit {}",
                    self.total_message_length, limits.max_message_bytes
                ),
            );
        }
        if self.total_message_length < self.fragment_length {
            return err(
                ErrorCode::InvalidTotalLength,
                format!(
                    "total message length {} is smaller than this fragment {}",
                    self.total_message_length, self.fragment_length
                ),
            );
        }
        if self.frame_count == 1 {
            if self.frame_index != 0 {
                return err(ErrorCode::FrameIndexOutOfRange, "single-frame message must use frame index 0");
            }
            if self.fragment_length != self.total_message_length {
                return err(ErrorCode::InvalidTotalLength, "single-frame message must carry the whole body");
            }
        }
        let stored = u32::from_be_bytes([bytes[44], bytes[45], bytes[46], bytes[47]]);
        let computed = crc32c(&bytes[0..44]);
        if stored != computed {
            return err(
                ErrorCode::HeaderCrcMismatch,
                format!("header CRC32C stored 0x{:08X}, computed 0x{:08X}", stored, computed),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> FrameHeader {
        let mut sid = [0u8; 16];
        for (i, b) in sid.iter_mut().enumerate() {
            *b = i as u8;
        }
        let mut h = FrameHeader::new(MessageType::Data, sid, 7, 0, 1, 11, 11);
        h.flags = types::flags::FINAL;
        h
    }

    #[test]
    fn header_is_exactly_48_bytes_and_roundtrips() {
        let h = sample();
        let b = h.encode();
        assert_eq!(b.len(), 48);
        assert_eq!(&b[0..4], b"NAYR");
        assert_eq!(u16::from_be_bytes([b[6], b[7]]), 48);
        assert_eq!(FrameHeader::decode_raw(&b).unwrap(), h);
    }

    #[test]
    fn big_endian_layout() {
        let mut h = sample();
        h.sequence = 0x0102_0304;
        h.fragment_length = 0x0000_0A0B;
        h.total_message_length = 0x0000_0A0B;
        let b = h.encode();
        assert_eq!(&b[28..32], &[1, 2, 3, 4]);
        assert_eq!(&b[36..40], &[0, 0, 0x0A, 0x0B]);
    }

    #[test]
    fn crc_covers_first_44_bytes() {
        let h = sample();
        let b = h.encode();
        assert_eq!(u32::from_be_bytes([b[44], b[45], b[46], b[47]]), crc32c(&b[0..44]));
        let mut tampered = b;
        tampered[28] ^= 0xFF;
        let parsed = FrameHeader::decode_raw(&tampered).unwrap();
        assert_eq!(
            parsed.validate(&tampered, &Limits::default()).unwrap_err().code,
            ErrorCode::HeaderCrcMismatch
        );
    }

    #[test]
    fn rejects_bad_magic_length_type() {
        let h = sample();
        let b = h.encode();
        let mut bad = b;
        bad[0] = b'X';
        assert_eq!(FrameHeader::decode_raw(&bad).unwrap_err().code, ErrorCode::BadMagic);

        let mut bad = b;
        bad[6..8].copy_from_slice(&64u16.to_be_bytes());
        assert_eq!(FrameHeader::decode_raw(&bad).unwrap_err().code, ErrorCode::BadHeaderLength);

        let mut bad = b;
        bad[8] = 99;
        assert_eq!(FrameHeader::decode_raw(&bad).unwrap_err().code, ErrorCode::UnknownMessageType);

        assert_eq!(FrameHeader::decode_raw(&b[..40]).unwrap_err().code, ErrorCode::TruncatedFrame);
    }

    #[test]
    fn version_reserved_and_counts() {
        let h = sample();

        let mut v2 = h.clone();
        v2.version = ProtocolVersion::new(2, 0);
        let b = v2.encode();
        assert_eq!(v2.validate(&b, &Limits::default()).unwrap_err().code, ErrorCode::UnsupportedVersion);

        let mut hz = h.clone();
        hz.frame_count = 0;
        let b = hz.encode();
        assert_eq!(hz.validate(&b, &Limits::default()).unwrap_err().code, ErrorCode::InvalidFrameCount);

        let mut hi = h.clone();
        hi.frame_index = 1;
        hi.frame_count = 1;
        let b = hi.encode();
        assert_eq!(hi.validate(&b, &Limits::default()).unwrap_err().code, ErrorCode::FrameIndexOutOfRange);

        let mut b = h.encode();
        b[10] = 1;
        let crc = crc32c(&b[0..44]);
        b[44..48].copy_from_slice(&crc.to_be_bytes());
        let parsed = FrameHeader::decode_raw(&b).unwrap();
        assert_eq!(parsed.validate(&b, &Limits::default()).unwrap_err().code, ErrorCode::BadReservedField);
    }
}
