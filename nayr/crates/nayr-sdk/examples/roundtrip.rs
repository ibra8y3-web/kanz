//! End-to-end example: text -> NAYR frame -> image -> PNG -> decode -> verify.

use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_sdk::*;

fn main() {
    let enc = nayr_create_encoder(P).unwrap();
    let dec = nayr_create_decoder(P).unwrap();

    let text = "NAYR: نقل البيانات بالضوء دون شبكة ولا حساب";
    let msg = nayr_encode_text(&enc, text).unwrap();
    println!("payload {} bytes -> frame {} bytes (capacity {})", text.len(), msg.frame_bytes.len(), msg.capacity_bytes);

    let canvas = nayr_render(&enc, &msg, 900).unwrap();
    let png = nayr_render_png(&enc, &msg, 900).unwrap();
    println!("rendered {}x{} px, PNG {} bytes", canvas.width, canvas.height, png.len());

    let got = nayr_decode_frame_png(&dec, &png).unwrap();
    println!("decoded {} bytes, rotation {} quarter-turns, {} bytes repaired",
        got.content.payload.len(), got.rotation, got.corrected_bytes);
    assert_eq!(got.content.payload, text.as_bytes());
    println!("content verified: {}", String::from_utf8_lossy(&got.content.payload));
}
