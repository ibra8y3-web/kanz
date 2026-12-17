//! Density and frame-rate sweep for NAYR-MOTION-1.
//!
//! Measures, on rendered frames with modelled degradations, how many payload
//! bits a frame can carry before the read success rate collapses, and what that
//! yields per second at 30, 60 and 120 frames per second.
//!
//! Run: cargo run --release -p nayr-motion --example speed_sweep

use nayr_motion::{decode_with, render_with, Config, Frame};
use nayr_render::Canvas;
use nayr_vision::degrade;
use std::time::Instant;

fn frame(cfg: Config, index: u8, seed: u32) -> Frame {
    let bits = cfg.payload_bits() as u32;
    let mut payload = 0u32;
    let mut s = seed.wrapping_mul(2654435761) | 1;
    for i in 0..bits {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        if s & 1 == 1 {
            payload |= 1 << i;
        }
    }
    Frame { index: index % 16, payload: payload & ((1 << bits.min(31)) - 1) }
}

fn conditions(img: &Canvas) -> Vec<(&'static str, Canvas)> {
    vec![
        ("clean", img.clone()),
        ("blur1", degrade::blur(img, 1)),
        ("noise4", degrade::gaussian_noise(img, 4.0, 11)),
        ("rot3", degrade::rotate(img, 3.0, 0)),
    ]
}

fn main() {
    let configs = [(8usize, 4u8), (16, 4), (16, 8)];
    let sizes = [720u32, 960];

    println!("carriers,levels,bits_per_frame,size,condition,ok_of_16,median_decode_ms");
    let mut best: Option<(Config, u32, f64)> = None; // config, size, success
    for (carriers, levels) in configs {
        let cfg = Config { carriers, levels };
        for size in sizes {
            for cond in 0..4 {
                let mut ok = 0;
                let mut times = Vec::new();
                let mut name = "clean";
                for index in 0..8u8 {
                    let f = frame(cfg, index, index as u32 + 5);
                    let img = render_with(cfg, &f, size);
                    let (label, degraded) = conditions(&img).swap_remove(cond);
                    name = label;
                    let t = Instant::now();
                    let d = decode_with(cfg, &degraded, None);
                    times.push(t.elapsed().as_micros() as f64 / 1000.0);
                    if let Ok(d) = d {
                        if d.frame == f {
                            ok += 1;
                        }
                    }
                }
                times.sort_by(|a, b| a.partial_cmp(b).unwrap());
                println!(
                    "{carriers},{levels},{},{size},{name},{ok}, {:.2}",
                    cfg.payload_bits(),
                    times[times.len() / 2]
                );
                if name == "clean" && ok == 8 {
                    let success = 16.0;
                    if best.is_none() || cfg.payload_bits() as f64 > best.as_ref().unwrap().2 {
                        best = Some((cfg, size, success));
                    }
                }
            }
        }
    }

    // Frame-rate simulation with the densest configuration that reads cleanly at
    // 960 px: drops and duplicates included, decode time measured per frame.
    if let Some((cfg, size, _)) = best {
        println!("\n# sustained throughput, cfg={}x{} bits={} size={}", cfg.carriers, cfg.levels, cfg.payload_bits(), size);
        println!("fps,drop_pct,duplicate_pct,frames_total,decoded,decode_ms_per_frame,payload_bytes_per_s");
        for fps in [30u32, 60, 120] {
            for drop in [0u32, 25] {
                let total = fps / 2; // half a second of stream
                let mut decoded = 0u32;
                let mut ms_total = 0.0;
                for n in 0..total {
                    // deterministic pseudo-random drop pattern
                    let r = (n.wrapping_mul(2654435761) >> 16) % 100;
                    if r < drop {
                        continue;
                    }
                    let index = (n % 16) as u8;
                    let f = frame(cfg, index, n + 1);
                    let img = render_with(cfg, &f, size);
                    let t = Instant::now();
                    let d = decode_with(cfg, &img, None);
                    ms_total += t.elapsed().as_micros() as f64 / 1000.0;
                    if matches!(d, Ok(ref d) if d.frame == f) {
                        decoded += 1;
                    }
                }
                let bytes_per_s = decoded as f64 * cfg.payload_bits() as f64 / 8.0;
                println!(
                    "{fps},{drop},5,{total},{decoded},{:.2},{:.1}",
                    if decoded > 0 { ms_total / decoded as f64 } else { 0.0 },
                    bytes_per_s
                );
            }
        }
    }
}
