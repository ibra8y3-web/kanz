use nayr_emblem::{render, EmblemConfig};
fn main() {
    let cfg = EmblemConfig::shipped();
    let text = "NAYR — صيغة رموز لأي تطبيق";
    let data = text.as_bytes();
    let img = render(&cfg, data, 1024);
    let mut out = format!("P5\n{} {}\n255\n", img.width, img.height).into_bytes();
    out.extend_from_slice(&img.px);
    std::fs::write("/tmp/emblem-final.pgm", out).unwrap();
    println!("emblem {} bytes payload, capacity {}", data.len(), cfg.capacity_bytes(1024));
}
