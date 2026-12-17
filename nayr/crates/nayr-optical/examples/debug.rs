use nayr_optical::*;
fn main() {
    let cfg = CodeConfig::shipped();
    let data: Vec<u8> = (0..188).map(|i| (i * 37 + 11) as u8).collect();
    let bits = encode(&cfg, &data).unwrap();
    let img = render(&cfg, &bits, 1024);
    let loc = locate(&cfg, &img).unwrap();
    println!("locate: cx {:.2} cy {:.2} scale {:.2} rot {:.3}", loc.cx, loc.cy, loc.scale, loc.rot);
    let got = sample(&cfg, &img, &loc).unwrap();
    let mut errs = Vec::new();
    for (i, (a, b)) in bits.iter().zip(got.iter()).enumerate() {
        if a != b {
            errs.push((i, (i / 2) / cfg.positions, (i / 2) % cfg.positions));
        }
    }
    println!("mismatched slots: {} of {}", errs.len(), bits.len());
    for e in errs.iter().take(20) {
        println!("  bit {} path {} slot {}", e.0, e.1, e.2);
    }
    println!("decode: {:?}", decode(&cfg, &img).err());
}
