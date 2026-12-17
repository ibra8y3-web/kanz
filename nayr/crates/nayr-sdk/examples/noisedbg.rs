use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_sdk::*;
use nayr_vision::degrade;

fn main() {
    let enc = nayr_create_encoder(P).unwrap();
    let dec = nayr_create_decoder(P).unwrap();
    let text: String = (0..64).map(|i| (b'a' + (i % 26) as u8) as char).collect();
    let msg = nayr_encode_text(&enc, &text).unwrap();
    let base = nayr_render(&enc, &msg, 640).unwrap();
    for sigma in [0.0, 4.0, 8.0, 16.0] {
        let c = if sigma == 0.0 { base.clone() } else { degrade::gaussian_noise(&base, sigma, 0x51ED) };
        match nayr_decode_frame(&dec, &c) {
            Ok(m) => println!("sigma {:4} OK corrected={} margin={:.3} payload_ok={}", sigma, m.corrected_bytes, m.mean_symbol_margin, m.content.payload == text.as_bytes()),
            Err(e) => println!("sigma {:4} ERR {}", sigma, e),
        }
    }
    for area in [0.02f64, 0.03, 0.04, 0.05, 0.08] {
        let h = area.sqrt() / 2.0;
        let c = degrade::occlude(&base, &[(0.5 - h, 0.5 - h, 0.5 + h, 0.5 + h)], 255);
        match nayr_decode_frame(&dec, &c) {
            Ok(m) => println!("occl {:4.0}% OK corrected={} ok={}", area * 100.0, m.corrected_bytes, m.content.payload == text.as_bytes()),
            Err(e) => println!("occl {:4.0}% ERR {}", area * 100.0, e),
        }
    }
}
