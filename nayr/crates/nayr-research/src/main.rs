//! Research runner: writes the raw measurements behind the authenticity report.
//!
//! Usage: cargo run --release -p nayr-research -- <output-dir>

use nayr_research::design_a::DesignA;
use nayr_research::design_b::DesignB;
use nayr_research::design_c::DesignC;
use nayr_research::harness::{measure, Design, RENDER_PX};
use std::fs;
use std::path::PathBuf;

fn main() {
    let dir = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&dir).expect("create output dir");

    let designs = vec![
        Design::A(DesignA::new(38, 32, 32)),
        Design::B(DesignB::new(38, 180)),
        Design::C(DesignC::new(32, 24, 24, 3)),
    ];

    let mut csv = String::from("design,capacity_bytes,frames,payload_bytes,condition,trials,successes,success_rate\n");
    let mut summary = String::from("{\n");
    summary.push_str(&format!("  \"render_px\": {},\n", RENDER_PX));
    summary.push_str("  \"designs\": [\n");
    let mut first = true;
    for d in &designs {
        for sweep in [("at_capacity", d.capacity_bytes().saturating_sub(8)), ("fixed_40B", 40usize)] {
            let rep = measure(d, sweep.1);
            for r in &rep.results {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{},{:.3}\n",
                    rep.design, rep.capacity_bytes, rep.frames, rep.payload_used, r.condition, r.trials,
                    r.successes, r.rate()
                ));
            }
            if !first {
                summary.push_str(",\n");
            }
            first = false;
            summary.push_str(&format!(
                "    {{\"design\": \"{}\", \"sweep\": \"{}\", \"capacity_bytes\": {}, \"frames\": {}, \"payload_bytes\": {}, \"mean_success\": {:.3}, \"worst_success\": {:.3}, \"encode_us_median\": {:.0}, \"decode_us_median\": {:.0}}}",
                rep.design, sweep.0, rep.capacity_bytes, rep.frames, rep.payload_used, rep.mean_rate(),
                rep.worst_rate(), rep.encode_us_median, rep.decode_us_median
            ));
            println!(
                "{} [{}] cap={}B payload={}B mean={:.2} worst={:.2} enc={:.0}us dec={:.0}us",
                rep.design, sweep.0, rep.capacity_bytes, rep.payload_used, rep.mean_rate(), rep.worst_rate(),
                rep.encode_us_median, rep.decode_us_median
            );
        }
    }
    summary.push_str("\n  ]\n}\n");

    fs::write(dir.join("phase-a-raw.csv"), csv).expect("write csv");
    fs::write(dir.join("phase-a-summary.json"), summary).expect("write json");
    println!("wrote {} and {}", dir.join("phase-a-raw.csv").display(), dir.join("phase-a-summary.json").display());
}
