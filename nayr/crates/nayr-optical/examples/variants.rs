//! Render several shapes at full capacity side by side, to choose by eye.
use nayr_optical::{encode, render, Canvas, CodeConfig};

fn save(img: &Canvas, path: &str) {
    let mut out = format!("P5\n{} {}\n255\n", img.width, img.height).into_bytes();
    out.extend_from_slice(&img.px);
    std::fs::write(path, out).unwrap();
}

fn tile(tiles: &[Canvas]) -> Canvas {
    let n = tiles.len() as u32;
    let cols = 3u32;
    let rows = (n + cols - 1) / cols;
    let s = tiles[0].width;
    let mut out = Canvas::white(s * cols);
    out.height = s * rows;
    out.px = vec![255; (out.width * out.height) as usize];
    for (i, t) in tiles.iter().enumerate() {
        let ox = (i as u32 % cols) * s;
        let oy = (i as u32 / cols) * s;
        for y in 0..s {
            for x in 0..s {
                out.px[((oy + y) * out.width + ox + x) as usize] = t.px[(y * s + x) as usize];
            }
        }
    }
    out
}

fn main() {
    let variants: Vec<(&str, CodeConfig)> = vec![
        ("run2 160pos", CodeConfig::shipped()),
        ("run3 192pos", CodeConfig {
            positions: 192,
            run: 3,
            ..CodeConfig::shipped()
        }),
        ("run4 192pos", CodeConfig {
            positions: 192,
            run: 4,
            ..CodeConfig::shipped()
        }),
    ];
    let mut tiles = Vec::new();
    for (name, cfg) in &variants {
        let data: Vec<u8> = (0..cfg.capacity_bytes())
            .map(|i| (i as u32 * 197 + 61) as u8)
            .collect();
        let bits = encode(cfg, &data).expect("encode");
        let img = render(cfg, &bits, 512);
        println!(
            "{name}: {} positions, run {}, {} levels, {} bytes payload, {} bits",
            cfg.positions,
            cfg.run,
            cfg.levels.len(),
            cfg.capacity_bytes(),
            cfg.bits()
        );
        tiles.push(img);
    }
    save(&tile(&tiles), "/tmp/optical-variants.pgm");
}
