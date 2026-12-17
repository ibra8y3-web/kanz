use nayr_research::design_a::DesignA;
use nayr_research::harness::CANONICAL_PPC;
use nayr_research::wire::wrap;

fn main() {
    let d = DesignA::new(38, 32, 32);
    let payload: Vec<u8> = (0..40u32).map(|i| (i * 7 % 256) as u8).collect();
    let wire = wrap(&payload);
    for px in [512u32, 600, 700] {
        let img = d.render(&wire, px);
        let canon = d.frame.rectify_to_canonical(&img, CANONICAL_PPC).unwrap();
        let back = d.decode_canonical(&canon, CANONICAL_PPC).unwrap();
        let mut bad = 0;
        let mut first_bad = None;
        for i in 0..wire.len() {
            if back[i] != wire[i] {
                bad += 1;
                if first_bad.is_none() { first_bad = Some(i); }
            }
        }
        println!("px {} bad bytes {} first {:?} (of {})", px, bad, first_bad, wire.len());
        if let Some(i) = first_bad {
            println!("  got {:08b} want {:08b}  byte {}", back[i], wire[i], i);
        }
    }
}
