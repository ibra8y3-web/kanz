//! Writes one static NAYR symbol as a PNG so it can be looked at.
use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_sdk::*;

fn main() {
    let enc = nayr_create_encoder(P).unwrap();
    let msg = nayr_encode_text(&enc, "NAYR — صيغة رموز لأي تطبيق").unwrap();
    let png = nayr_render_png(&enc, &msg, 1024).unwrap();
    std::fs::write("/tmp/nayr-static.png", &png).unwrap();
    println!("wrote /tmp/nayr-static.png ({} bytes)", png.len());
}
