//! Render the shipped optical code to PGM files for inspection.
use nayr_optical::{encode, render, Canvas, CodeConfig};

fn save(img: &Canvas, path: &str) {
    let mut out = format!("P5\n{} {}\n255\n", img.width, img.height).into_bytes();
    out.extend_from_slice(&img.px);
    std::fs::write(path, out).unwrap();
}

fn full(cfg: &CodeConfig) -> Vec<u8> {
    (0..cfg.capacity_bytes())
        .map(|i| (i as u32 * 197 + 61) as u8)
        .collect()
}

fn main() {
    let cfg = CodeConfig::shipped();
    let data = full(&cfg);
    let bits = encode(&cfg, &data).expect("encode");
    save(&render(&cfg, &bits, 1024), "/tmp/optical-full.pgm");

    let short = b"NAYR - optical code";
    let bits2 = encode(&cfg, short).expect("encode");
    save(&render(&cfg, &bits2, 1024), "/tmp/optical-short.pgm");

    // The one-bit variant at its own full capacity, for comparison only.
    let one = CodeConfig::one_bit();
    let odata = full(&one);
    let obits = encode(&one, &odata).expect("encode");
    save(&render(&one, &obits, 1024), "/tmp/optical-onebit.pgm");

    println!(
        "shipped: {} bytes of {} capacity, {} bits over {} paths, {} level(s)",
        data.len(),
        cfg.capacity_bytes(),
        cfg.bits(),
        cfg.paths,
        cfg.levels.len()
    );
    println!(
        "one-bit: {} bytes of {} capacity, {} bits",
        odata.len(),
        one.capacity_bytes(),
        one.bits()
    );
}
