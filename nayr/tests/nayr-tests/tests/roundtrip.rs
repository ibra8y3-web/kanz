//! Round-trip tests: original data -> encode -> render -> load image -> decode
//! -> recovered data, compared byte for byte (spec §16.2).

use nayr_core::ErrorCode;
use nayr_data::ContentType;
use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_sdk::*;
use nayr_vision::read_png;

fn text_of(n: usize) -> String {
    let alphabet = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 .,:-";
    let chars: Vec<char> = alphabet.chars().collect();
    (0..n).map(|i| chars[(i * 7 + i / 3) % chars.len()]).collect()
}

#[test]
fn text_roundtrip_across_sizes_and_render_widths() {
    let enc = nayr_create_encoder(P).unwrap();
    let dec = nayr_create_decoder(P).unwrap();
    let max = nayr_max_payload(&enc, ContentType::Text).unwrap();
    for len in [0usize, 1, 2, 17, 64, 200, max / 2, max] {
        let text = text_of(len);
        let msg = nayr_encode_text(&enc, &text).unwrap();
        for width in [384u32, 512, 640, 900, 1280] {
            let canvas = nayr_render(&enc, &msg, width).unwrap();
            let got = nayr_decode_frame(&dec, &canvas)
                .unwrap_or_else(|e| panic!("len {} width {}: {}", len, width, e));
            assert_eq!(got.content.payload, text.as_bytes(), "len {} width {}", len, width);
            assert_eq!(got.correction_summary(), 0, "clean image needs no repair");
        }
    }
}

#[test]
fn binary_payload_roundtrip_is_bit_exact() {
    let enc = nayr_create_encoder(P).unwrap();
    let dec = nayr_create_decoder(P).unwrap();
    for len in [1usize, 2, 3, 255, 256, 300] {
        let payload: Vec<u8> = (0..len).map(|i| ((i * 37 + 11) % 256) as u8).collect();
        let msg = nayr_encode(&enc, ContentType::Binary, &payload).unwrap();
        let canvas = nayr_render(&enc, &msg, 700).unwrap();
        let got = nayr_decode_frame(&dec, &canvas).unwrap();
        assert_eq!(got.content.payload, payload, "len {}", len);
        assert_eq!(got.content.content_type, ContentType::Binary);
    }
}

#[test]
fn utf8_arabic_content_survives() {
    let enc = nayr_create_encoder(P).unwrap();
    let dec = nayr_create_decoder(P).unwrap();
    let text = "تقنية الاتصال البصري NAYR: نقل البيانات بالضوء دون شبكة";
    let msg = nayr_encode_text(&enc, text).unwrap();
    let canvas = nayr_render(&enc, &msg, 800).unwrap();
    let got = nayr_decode_frame(&dec, &canvas).unwrap();
    assert_eq!(std::str::from_utf8(&got.content.payload).unwrap(), text);
}

#[test]
fn png_file_path_roundtrip() {
    let enc = nayr_create_encoder(P).unwrap();
    let dec = nayr_create_decoder(P).unwrap();
    let text = "PNG path roundtrip: render -> bytes -> read -> decode";
    let msg = nayr_encode_text(&enc, text).unwrap();
    let png = nayr_render_png(&enc, &msg, 800).unwrap();
    // the image really is a PNG file that the reader parses
    let image = read_png(&png, 4096).unwrap();
    assert_eq!(image.width, image.height);
    let got = nayr_decode_frame_png(&dec, &png).unwrap();
    assert_eq!(got.content.payload, text.as_bytes());
}

#[test]
fn every_payload_size_up_to_capacity_is_encodable() {
    let enc = nayr_create_encoder(P).unwrap();
    let max = nayr_max_payload(&enc, ContentType::Text).unwrap();
    for len in (0..=max).step_by(37) {
        let msg = nayr_encode_text(&enc, &text_of(len)).unwrap();
        assert!(msg.frame_bytes.len() <= P.frame_capacity());
    }
    assert_eq!(
        nayr_encode_text(&enc, &text_of(max + 1)).unwrap_err().code,
        ErrorCode::LimitExceeded
    );
}
