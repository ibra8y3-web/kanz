//! Security and robustness tests (spec §16.5): the decoder is fed hostile and
//! malformed input and must always answer with an error code, never with data
//! it did not verify and never with a panic.

use nayr_core::{ErrorCode, Limits};
use nayr_data::ContentModel;
use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_sdk::*;
use nayr_wire::{Frame, FrameHeader, MessageType};

fn sample_frame(len: usize) -> Vec<u8> {
    let mut h = FrameHeader::new(MessageType::Data, [5u8; 16], 1, 0, 1, 0, len as u32);
    h.flags = nayr_wire::flags::FINAL;
    Frame::new(h, vec![0x41; len]).encode()
}

#[test]
fn corrupted_header_and_body_are_rejected() {
    let f = sample_frame(32);
    for pos in [0usize, 3, 4, 6, 8, 9, 10, 20, 28, 33, 40, 44, 47, 48, 60, f.len() - 1] {
        let mut bad = f.clone();
        bad[pos] ^= 0x5A;
        assert!(nayr_validate_frame(&bad).is_err(), "byte {} corruption was accepted", pos);
    }
}

#[test]
fn absurd_lengths_are_refused_before_allocation() {
    let limits = Limits::default();
    let mut h = FrameHeader::new(MessageType::Data, [0u8; 16], 1, 0, 1, 0, 0);
    h.fragment_length = u32::MAX;
    h.total_message_length = u32::MAX;
    let bytes = h.encode();
    let e = FrameHeader::decode_raw(&bytes).unwrap().validate(&bytes, &limits).unwrap_err();
    assert_eq!(e.code, ErrorCode::FragmentLengthMismatch);

    let mut h = FrameHeader::new(MessageType::Data, [0u8; 16], 1, 0, 5000, 1, 1);
    h.total_message_length = 1;
    let bytes = h.encode();
    let e = FrameHeader::decode_raw(&bytes).unwrap().validate(&bytes, &limits).unwrap_err();
    assert_eq!(e.code, ErrorCode::InvalidFrameCount);
}

#[test]
fn random_garbage_never_panics() {
    let mut state = 0x1234_5678u64;
    for _ in 0..2000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let len = (state % 200) as usize;
        let bytes: Vec<u8> = (0..len).map(|i| ((state >> ((i % 8) * 8)) as u8) ^ (i as u8)).collect();
        let _ = nayr_validate_frame(&bytes);
        let _ = nayr_validate_message(&bytes);
    }
}

#[test]
fn tampered_content_model_is_rejected() {
    let model = ContentModel::from_text("security: this payload must not be delivered if edited");
    let bytes = model.encode();
    for pos in [0usize, 3, 8, 20, 40, bytes.len() - 1] {
        let mut bad = bytes.clone();
        bad[pos] ^= 0x01;
        assert!(nayr_validate_message(&bad).is_err(), "edit at {} was accepted", pos);
    }
}

#[test]
fn unsupported_version_and_features_are_refused() {
    let enc = nayr_create_encoder(P).unwrap();
    let msg = nayr_encode_text(&enc, "feature flags").unwrap();
    let mut bytes = msg.frame_bytes.clone();
    bytes[9] |= 0x04; // ENCRYPTED flag
    let hcrc = nayr_wire::crc32c(&bytes[0..44]);
    bytes[44..48].copy_from_slice(&hcrc.to_be_bytes());
    let body_len = bytes.len() - 52;
    let fcrc = nayr_wire::crc32c(&bytes[0..48 + body_len]);
    bytes[48 + body_len..].copy_from_slice(&fcrc.to_be_bytes());
    let frame = Frame::parse(&bytes, &Limits::default()).unwrap();
    assert_eq!(nayr_wire::unsupported_feature(frame.header.flags), Some(ErrorCode::NotImplemented));

    let mut v2 = msg.frame_bytes.clone();
    v2[4] = 2;
    let hcrc = nayr_wire::crc32c(&v2[0..44]);
    v2[44..48].copy_from_slice(&hcrc.to_be_bytes());
    assert_eq!(nayr_validate_frame(&v2).unwrap_err().code, ErrorCode::UnsupportedVersion);
}

#[test]
fn image_bombs_are_refused() {
    let png = nayr_render::encode_gray(4, 4, &[0u8; 16]);
    assert_eq!(nayr_vision::read_png(&png, 2).unwrap_err().code, ErrorCode::ImageTooLarge);
}

#[test]
fn wrong_profile_image_is_rejected() {
    let enc = nayr_create_encoder(P).unwrap();
    let msg = nayr_encode_text(&enc, "profile check").unwrap();
    let canvas = nayr_render(&enc, &msg, 600).unwrap();
    let mut other = P;
    other.id = 9;
    other.name = "NVGF-STATIC-9";
    let dec = nayr_create_decoder(other).unwrap();
    assert_eq!(nayr_decode_frame(&dec, &canvas).unwrap_err().code, ErrorCode::ProfileMismatch);
}
