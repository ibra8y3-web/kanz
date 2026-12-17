//! Renders a few motion frames to PGM so the drawing can be looked at.
use nayr_motion::{render_with, Config, Frame};

fn main() {
    let cfg = Config::shipped();
    let payload = 0b1011_0011_0101_1110u32;
    for index in 0..4u8 {
        let c = render_with(cfg, &Frame { index, payload }, 512);
        let mut out = format!("P5\n{} {}\n255\n", c.width, c.height).into_bytes();
        out.extend_from_slice(&c.px);
        std::fs::write(format!("/tmp/motion-{index}.pgm"), out).unwrap();
    }
    println!("wrote 4 frames");
}
