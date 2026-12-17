use nayr_research::design_a::DesignA;
use nayr_research::harness::CANONICAL_PPC;
use nayr_research::wire::wrap;
use nayr_vision::degrade;
use nayr_vision::ops::detect_frame;

fn main() {
    let d = DesignA::new(38, 32, 32);
    let payload: Vec<u8> = (0..40u32).map(|i| (i * 7 % 256) as u8).collect();
    let wire = wrap(&payload);
    let img = d.render(&wire, 512);
    let cases: Vec<(&str, nayr_render::Canvas)> = vec![
        ("clean", img.clone()),
        ("noise8", degrade::gaussian_noise(&img, 8.0, 0x51ED)),
        ("noise16", degrade::gaussian_noise(&img, 16.0, 0x51EE)),
        ("dim", degrade::tone(&img, 2.0, 0.55, 0.0)),
        ("rot45", degrade::rotate(&img, 45.0, 255)),
        ("persp6", degrade::perspective(&img, 0.06)),
        ("blur2", degrade::blur(&img, 2)),
        ("motion5", degrade::motion_blur(&img, 5, 30.0)),
        ("scale0.6", degrade::scale(&img, 0.6)),
    ];
    for (name, c) in cases {
        match detect_frame(&c) {
            Ok(det) => {
                let canon = d.frame.rectify_to_canonical(&c, CANONICAL_PPC).unwrap();
                let back = d.decode_canonical(&canon, CANONICAL_PPC).unwrap();
                let ok = &back[..wire.len()] == &wire[..];
                let mut bad = 0;
                for i in 0..wire.len() {
                    if back[i] != wire[i] { bad += 1; }
                }
                println!("{:9} detect ok conf={:.2} decode_ok={} bad_bytes={}", name, det.border_darkness, ok, bad);
            }
            Err(e) => println!("{:9} detect FAILED: {}", name, e),
        }
    }
}
