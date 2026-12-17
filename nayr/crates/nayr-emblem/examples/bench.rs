//! Measured emblem decode time, printed as a table.
use nayr_emblem::{decode, render, EmblemConfig};
use std::time::Instant;

fn main() {
    let cfg = EmblemConfig::shipped();
    let data: Vec<u8> = (0..104).map(|i| (i * 37 % 251) as u8).collect();
    println!("size,decode_ms_median,decode_ms_max,capacity_bytes");
    for size in [768u32, 1024, 1536] {
        let img = render(&cfg, &data, size);
        let mut times = Vec::new();
        for _ in 0..30 {
            let t = Instant::now();
            let out = decode(&cfg, &img).expect("decode");
            times.push(t.elapsed().as_secs_f64() * 1000.0);
            if &out[..data.len()] != &data[..] {
                eprintln!("mismatch at size {size}");
                std::process::exit(1);
            }
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("{},{:.2},{:.2},{}", size, times[times.len() / 2], times[times.len() - 1], cfg.capacity_bytes(size));
    }
}
