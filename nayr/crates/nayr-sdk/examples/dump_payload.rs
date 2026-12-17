use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_sdk::*;
fn main() {
    let enc = nayr_create_encoder(P).unwrap();
    let msg = nayr_encode_text(&enc, "NAYR — صيغة رموز لأي تطبيق").unwrap();
    std::fs::write("/tmp/payload.bin", &msg.content.payload).unwrap();
    println!("payload {} bytes", msg.content.payload.len());
}
