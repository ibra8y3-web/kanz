//! Compatibility tests (spec §18): fixed vectors, version rules, the profile
//! registry and documented error codes must stay stable so an independent NAYR
//! implementation can check itself against this one.

use nayr_core::{ErrorCode, Limits};
use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_wire::{Frame, FrameHeader, MessageType};

#[test]
fn header_vector_matches_the_documented_bytes() {
    let mut h = FrameHeader::new(MessageType::Data, [0u8; 16], 0x01020304, 0, 1, 5, 5);
    h.flags = 0x01;
    let bytes = h.encode();
    assert_eq!(&bytes[0..4], b"NAYR");
    assert_eq!(bytes[4], 1);
    assert_eq!(bytes[5], 0);
    assert_eq!(&bytes[6..8], &[0, 48]);
    assert_eq!(bytes[8], 5);
    assert_eq!(bytes[9], 1);
    assert_eq!(&bytes[10..12], &[0, 0]);
    assert_eq!(&bytes[28..32], &[1, 2, 3, 4]);
    assert_eq!(&bytes[32..34], &[0, 0]);
    assert_eq!(&bytes[34..36], &[0, 1]);
    assert_eq!(&bytes[36..40], &[0, 0, 0, 5]);
    assert_eq!(&bytes[40..44], &[0, 0, 0, 5]);
    assert_eq!(
        u32::from_be_bytes([bytes[44], bytes[45], bytes[46], bytes[47]]),
        nayr_wire::crc32c(&bytes[0..44])
    );
}

#[test]
fn crc32c_check_value_is_stable() {
    assert_eq!(nayr_wire::crc32c(b"123456789"), 0xE306_9283);
}

#[test]
fn profile_registry_is_stable() {
    assert_eq!(P.name, "NVGF-STATIC-1");
    assert_eq!(P.id, 1);
    assert_eq!(P.version, 1);
    assert_eq!(P.cols, 32);
    assert_eq!(P.rows, 29);
    assert_eq!(P.bits_per_cell, 5);
    assert_eq!(P.rs_blocks, 4);
    assert_eq!(P.rs_parity, 22);
    assert_eq!(P.cells(), 928);
    assert_eq!(P.payload_bytes(), 580);
    assert_eq!(P.data_bytes(), 492);
    assert_eq!(P.frame_capacity(), 484);
    assert_eq!(nayr_profiles::all().len(), 1, "only implemented profiles are advertised");
}

#[test]
fn error_codes_are_stable() {
    assert_eq!(ErrorCode::BadMagic.code(), 2000);
    assert_eq!(ErrorCode::HeaderCrcMismatch.code(), 2003);
    assert_eq!(ErrorCode::FrameCrcMismatch.code(), 2004);
    assert_eq!(ErrorCode::HashMismatch.code(), 3002);
    assert_eq!(ErrorCode::EccUncorrectable.code(), 5000);
    assert_eq!(ErrorCode::NotImplemented.code(), 9000);
    assert_eq!(ErrorCode::BadMagic.name(), "BAD_MAGIC");
}

#[test]
fn capabilities_report_only_what_is_implemented() {
    let c = nayr_sdk::nayr_get_capabilities();
    assert!(c.static_encode && c.static_decode);
    assert!(c.sequential_transfer, "phase D delivered sequential transfer");
    assert!(c.interactive_sessions, "phase F delivered interactive sessions");
    assert!(c.encryption, "phase F delivered authenticated encryption");
    assert!(!c.compression, "compression is still not implemented");
    assert_eq!(c.protocol, "NAYR/1");
}

#[test]
fn minor_version_is_forward_compatible_major_is_not() {
    let mut h = FrameHeader::new(MessageType::Data, [1u8; 16], 1, 0, 1, 4, 4);
    h.version = nayr_core::ProtocolVersion::new(1, 9);
    let bytes = h.encode();
    assert!(FrameHeader::decode_raw(&bytes).unwrap().validate(&bytes, &Limits::default()).is_ok());

    h.version = nayr_core::ProtocolVersion::new(2, 0);
    let bytes = h.encode();
    assert_eq!(
        FrameHeader::decode_raw(&bytes).unwrap().validate(&bytes, &Limits::default()).unwrap_err().code,
        ErrorCode::UnsupportedVersion
    );
}

#[test]
fn frame_parse_rejects_short_and_long_input() {
    let h = FrameHeader::new(MessageType::Data, [0u8; 16], 1, 0, 1, 3, 3);
    let f = Frame::new(h, vec![1, 2, 3]).encode();
    assert!(Frame::parse(&f, &Limits::default()).is_ok());
    assert!(Frame::parse(&f[..f.len() - 1], &Limits::default()).is_err());
    let mut longer = f.clone();
    longer.push(0);
    assert!(Frame::parse(&longer, &Limits::default()).is_err());
}
