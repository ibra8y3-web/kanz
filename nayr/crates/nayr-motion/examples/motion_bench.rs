//! Motion decode timing: how many frames per second the decoder can sustain.
//! Run: cargo run --release -p nayr-motion --example motion_bench

use nayr_motion::{decode, render, Frame, CARRIERS};
use std::time::Instant;

fn frame(index: u8, seed: u32) -> Frame {
    let payload = (0..CARRIERS).fold(0u32, |acc, i| {
        let v = (seed.wrapping_mul(2654435761) >> (i * 2)) & 3;
        acc | (v << (2 * i))
    });
    Frame::new(index, payload)
}

fn main() {
    println!("size,frames,decode_ms_median,decode_ms_max,fps_single_thread");
    for size in [480u32, 640, 720, 960, 1280] {
        let mut times = Vec::new();
        let mut ok = 0;
        for index in 0..16u8 {
            let f = frame(index, index as u32 + 3);
            let img = render(&f, size);
            let t = Instant::now();
            let d = decode(&img, None);
            let ms = t.elapsed().as_micros() as f64 / 1000.0;
            times.push(ms);
            if matches!(d, Ok(ref d) if d.frame == f) {
                ok += 1;
            }
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = times[times.len() / 2];
        let max = times[times.len() - 1];
        println!(
            "{size},16/{ok} ok,{median:.2},{max:.2},{:.0}",
            1000.0 / median
        );
    }
}
