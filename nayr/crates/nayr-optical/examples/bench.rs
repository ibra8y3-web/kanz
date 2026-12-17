//! Measure render and decode time for the shipped optical code.
use nayr_optical::{decode, encode, render, CodeConfig};
use std::time::Instant;

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let cfg = CodeConfig::shipped();
    let data: Vec<u8> = (0..cfg.capacity_bytes()).map(|i| (i * 37 + 11) as u8).collect();
    let bits = encode(&cfg, &data).unwrap();
    for size in [768u32, 1024, 1536, 2048] {
        let img = render(&cfg, &bits, size);
        let mut dec = Vec::new();
        for _ in 0..20 {
            let t = Instant::now();
            let got = decode(&cfg, &img).expect("decode");
            dec.push(t.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(got, data);
        }
        let mut ren = Vec::new();
        for _ in 0..5 {
            let t = Instant::now();
            let _ = render(&cfg, &bits, size);
            ren.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        println!(
            "size {size:5}  decode median {:7.2} ms  render median {:7.2} ms",
            median(dec),
            median(ren)
        );
    }
}
