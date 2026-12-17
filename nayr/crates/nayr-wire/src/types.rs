//! NAYR/1 message types and flag bits (spec §7.1, §7.2).

use nayr_core::{err, ErrorCode, NayrResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum MessageType {
    Hello = 1,
    HelloAck = 2,
    Capabilities = 3,
    Init = 4,
    Data = 5,
    Ack = 6,
    Nack = 7,
    Retry = 8,
    Verify = 9,
    Complete = 10,
    Cancel = 11,
    Error = 12,
    Close = 13,
}

impl MessageType {
    pub fn from_u8(v: u8) -> Option<MessageType> {
        use MessageType::*;
        Some(match v {
            1 => Hello,
            2 => HelloAck,
            3 => Capabilities,
            4 => Init,
            5 => Data,
            6 => Ack,
            7 => Nack,
            8 => Retry,
            9 => Verify,
            10 => Complete,
            11 => Cancel,
            12 => Error,
            13 => Close,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        use MessageType::*;
        match self {
            Hello => "HELLO",
            HelloAck => "HELLO_ACK",
            Capabilities => "CAPABILITIES",
            Init => "INIT",
            Data => "DATA",
            Ack => "ACK",
            Nack => "NACK",
            Retry => "RETRY",
            Verify => "VERIFY",
            Complete => "COMPLETE",
            Cancel => "CANCEL",
            Error => "ERROR",
            Close => "CLOSE",
        }
    }

    /// Types that carry a content-model body. The others carry short control
    /// bodies defined in protocol/message-types.md.
    pub fn carries_content(self) -> bool {
        matches!(self, MessageType::Data | MessageType::Init | MessageType::Verify)
    }
}

/// Flag bits. Bits 5..7 are reserved and must be zero.
pub mod flags {
    /// Last message of this transfer / session.
    pub const FINAL: u8 = 0x01;
    /// Body payload is compressed (not implemented in this build).
    pub const COMPRESSED: u8 = 0x02;
    /// Body payload is encrypted (not implemented in this build).
    pub const ENCRYPTED: u8 = 0x04;
    /// Body carries a detached signature (not implemented in this build).
    pub const SIGNED: u8 = 0x08;
    /// Sender expects an acknowledgement.
    pub const ACK_REQUESTED: u8 = 0x10;
    pub const RESERVED_MASK: u8 = 0xE0;
}

pub fn validate_flags(flags: u8) -> NayrResult<()> {
    if flags & flags::RESERVED_MASK != 0 {
        return err(
            ErrorCode::BadReservedField,
            format!("flag bits 5..7 are reserved and must be zero (got 0x{:02X})", flags),
        );
    }
    Ok(())
}

/// Which claimed feature this build cannot honour, if any. Used when a body is
/// about to be handed to an application: NAYR refuses to deliver content it
/// cannot verify (spec §2.10, §11.4).
pub fn unsupported_feature(flags: u8) -> Option<ErrorCode> {
    if flags & flags::COMPRESSED != 0 {
        return Some(ErrorCode::UnsupportedCompression);
    }
    if flags & flags::ENCRYPTED != 0 {
        return Some(ErrorCode::NotImplemented);
    }
    if flags & flags::SIGNED != 0 {
        return Some(ErrorCode::NotImplemented);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_names_and_codes() {
        for code in 1..=13u8 {
            let t = MessageType::from_u8(code).unwrap();
            assert_eq!(t as u8, code);
            assert!(!t.name().is_empty());
        }
        assert!(MessageType::from_u8(0).is_none());
        assert!(MessageType::from_u8(14).is_none());
        assert!(MessageType::from_u8(255).is_none());
        assert!(MessageType::Data.carries_content());
        assert!(!MessageType::Ack.carries_content());
    }

    #[test]
    fn reserved_flag_bits_rejected() {
        validate_flags(0x1F).unwrap();
        assert_eq!(validate_flags(0x20).unwrap_err().code, ErrorCode::BadReservedField);
        assert_eq!(validate_flags(0x80).unwrap_err().code, ErrorCode::BadReservedField);
        assert_eq!(unsupported_feature(flags::ENCRYPTED), Some(ErrorCode::NotImplemented));
        assert_eq!(unsupported_feature(flags::COMPRESSED), Some(ErrorCode::UnsupportedCompression));
        assert_eq!(unsupported_feature(flags::FINAL), None);
    }
}
