//! Per-frame timing budget for a live (motion) capture pipeline.
//!
//! Measures, for several image widths, how long this engine takes to render one
//! frame and to decode one frame back. A live scheme at 30 or 60 fps has 33 or
//! 16 ms per frame for the whole decode path, so this number decides whether a
//! motion design is feasible at all with the current decoder.
//!
//! Run: cargo run --release -p nayr-ffi --example timing > benchmarks/reports/motion-budget.csv

use std::time::Instant;

fn main() {
    println!("width,encode_us,render_us,decode_ms,median_decode_ms,trials");
    let text = "NAYR live symbol budget";
    let frame = nayr_ffi::encode_text(text).expect("encode");
    for width in [480u32, 640, 800, 960, 1280, 1600] {
        let mut render_us = Vec::new();
        let mut decode_ms = Vec::new();
        for _ in 0..7 {
            let t = Instant::now();
            let (w, h, px) = nayr_ffi::render_gray(&frame, width).expect("render");
            render_us.push(t.elapsed().as_micros() as u64);

            let t = Instant::now();
            let back = nayr_ffi::decode_gray(&px, w, h).expect("decode");
            assert_eq!(back, frame);
            decode_ms.push(t.elapsed().as_micros() as f64 / 1000.0);
        }
        render_us.sort_unstable();
        decode_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "{width},{},{:.0},{:.2},{:.2},7",
            render_us[0],
            render_us[render_us.len() / 2],
            decode_ms[decode_ms.len() / 2],
            decode_ms[decode_ms.len() / 2],
        );
    }
}
