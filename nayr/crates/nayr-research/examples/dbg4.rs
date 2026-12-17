use nayr_research::design_a::DesignA;
use nayr_research::harness::CANONICAL_PPC as S;
use nayr_research::wire::wrap;
use nayr_vision::degrade;
use nayr_vision::ops::{detect_frame, rectify};

fn main() {
    let d = DesignA::new(38, 32, 32);
    let payload: Vec<u8> = (0..40u32).map(|i| (i * 7 % 256) as u8).collect();
    let wire = wrap(&payload);
    let img = d.render(&wire, 512);
    let rot = degrade::rotate(&img, 45.0, 255);
    let det = detect_frame(&rot).unwrap();
    println!("quad {:?}", det.quad);
    let canon = rectify(&rot, &det.quad, d.frame.size as u32 * S, d.frame.size as u32 * S);
    let sf = S as f64;
    // marker darkness at the four corner windows of the canonical image
    for (name, x, y) in [("TL", 1.0, 1.0), ("TR", 36.0, 1.0), ("BL", 1.0, 36.0), ("BR", 36.0, 36.0)] {
        let mut sum = 0.0;
        let mut n = 0.0;
        for iy in 0..8 {
            for ix in 0..8 {
                let px = ((x + 0.1) * sf + ix as f64 * sf * 0.1) as u32;
                let py = ((y + 0.1) * sf + iy as f64 * sf * 0.1) as u32;
                sum += (255 - canon.get(px, py)) as f64 / 255.0;
                n += 1.0;
            }
        }
        println!("{} marker darkness {:.2}", name, sum / n);
    }
    // compare with rectification of the unrotated render
    let det0 = detect_frame(&img).unwrap();
    let canon0 = rectify(&img, &det0.quad, d.frame.size as u32 * S, d.frame.size as u32 * S);
    let mut diff = 0;
    for i in 0..canon.px.len() {
        if (canon.px[i] as i32 - canon0.px[i] as i32).abs() > 60 { diff += 1; }
    }
    println!("pixels differing between rot45 rect and upright rect: {} of {}", diff, canon.px.len());
    // try all four rotations of the canonical image and report which one matches canon0
    for k in 0..4u8 {
        let mut diff = 0;
        for y in 0..canon.height {
            for x in 0..canon.width {
                let (rx, ry) = match k {
                    0 => (x, y),
                    1 => (canon.width - 1 - y, x),
                    2 => (canon.width - 1 - x, canon.height - 1 - y),
                    _ => (y, canon.height - 1 - x),
                };
                if (canon.get(rx, ry) as i32 - canon0.get(x, y) as i32).abs() > 60 { diff += 1; }
            }
        }
        println!("rotation k={} differing pixels {}", k, diff);
    }
}
