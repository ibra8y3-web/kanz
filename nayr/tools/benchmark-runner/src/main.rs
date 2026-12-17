//! NAYR benchmark runner.
//!
//! Everything printed and written here comes from real runs: each trial
//! encodes, renders, degrades, decodes and compares bytes. No number is
//! estimated (spec §16.7, §17).

use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_render::Canvas;
use nayr_sdk::{
    nayr_create_decoder, nayr_create_encoder, nayr_decode_frame, nayr_encode_text, nayr_max_payload,
    nayr_render, nayr_render_png, nayr_decode_frame_png,
};
use nayr_vision::degrade;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

fn conditions() -> Vec<(&'static str, fn(&Canvas) -> Canvas)> {
    vec![
        ("clean", |c| c.clone()),
        ("rot5", |c| degrade::rotate(c, 5.0, 255)),
        ("rot10", |c| degrade::rotate(c, 10.0, 255)),
        ("rot20", |c| degrade::rotate(c, 20.0, 255)),
        ("rot30", |c| degrade::rotate(c, 30.0, 255)),
        ("rot45", |c| degrade::rotate(c, 45.0, 255)),
        ("scale0.6", |c| degrade::scale(c, 0.6)),
        ("scale0.8", |c| degrade::scale(c, 0.8)),
        ("scale1.5", |c| degrade::scale(c, 1.5)),
        ("scale2.0", |c| degrade::scale(c, 2.0)),
        ("noise8", |c| degrade::gaussian_noise(c, 8.0, 0x51ED)),
        ("noise16", |c| degrade::gaussian_noise(c, 16.0, 0x51EE)),
        ("noise24", |c| degrade::gaussian_noise(c, 24.0, 0x51EF)),
        ("blur1", |c| degrade::blur(c, 1)),
        ("blur2", |c| degrade::blur(c, 2)),
        ("dim", |c| degrade::tone(c, 2.0, 0.55, 0.0)),
        ("bright", |c| degrade::tone(c, 0.55, 1.35, 0.0)),
        // occlusion areas are exact fractions of the image area
        ("occlude1pct", |c| degrade::occlude(c, &[(0.39, 0.39, 0.49, 0.49)], 255)),
        ("occlude2pct", |c| degrade::occlude(c, &[(0.36, 0.36, 0.50, 0.50)], 255)),
        ("occlude3pct", |c| degrade::occlude(c, &[(0.33, 0.33, 0.5033, 0.5033)], 255)),
        ("occlude4pct", |c| degrade::occlude(c, &[(0.30, 0.30, 0.50, 0.50)], 255)),
        ("occlude5pct", |c| degrade::occlude(c, &[(0.28, 0.28, 0.5036, 0.5036)], 255)),
        ("occlude8pct", |c| degrade::occlude(c, &[(0.22, 0.22, 0.5028, 0.5028)], 255)),
        ("persp3", |c| degrade::perspective(c, 0.03)),
        ("persp6", |c| degrade::perspective(c, 0.06)),
        ("motion5", |c| degrade::motion_blur(c, 5, 30.0)),
    ]
}

fn payload(n: usize, seed: u64) -> String {
    let mut s = String::with_capacity(n);
    let mut state = seed | 1;
    for _ in 0..n {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let v = (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as u32 % 62;
        s.push(match v {
            0..=9 => (b'0' + v as u8) as char,
            10..=35 => (b'a' + (v - 10) as u8) as char,
            36..=61 => (b'A' + (v - 36) as u8) as char,
            _ => ' ',
        });
    }
    s
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    if v.is_empty() {
        0.0
    } else {
        v[v.len() / 2]
    }
}

fn main() {
    let dir = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    fs::create_dir_all(&dir).expect("create report dir");
    let enc = nayr_create_encoder(P).unwrap();
    let dec = nayr_create_decoder(P).unwrap();

    let max_payload = nayr_max_payload(&enc, nayr_data::ContentType::Text).unwrap();
    println!("profile {} capacity {} bytes, max text payload {} bytes", P.name, P.frame_capacity(), max_payload);

    // ---- round trip over render sizes -------------------------------------
    let mut size_csv = String::from("render_px,payload_bytes,ok,encode_us,render_us,decode_us\n");
    for width in [256u32, 320, 384, 448, 512, 640, 768, 1024, 1536, 2048] {
        for len in [16usize, max_payload / 2, max_payload] {
            let text = payload(len, 0x1234 + len as u64);
            let t0 = Instant::now();
            let msg = nayr_encode_text(&enc, &text).unwrap();
            let encode_us = t0.elapsed().as_secs_f64() * 1e6;
            let t1 = Instant::now();
            let canvas = match nayr_render(&enc, &msg, width) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let render_us = t1.elapsed().as_secs_f64() * 1e6;
            let t2 = Instant::now();
            let got = nayr_decode_frame(&dec, &canvas);
            let decode_us = t2.elapsed().as_secs_f64() * 1e6;
            let ok = match &got {
                Ok(m) => m.content.payload == text.as_bytes(),
                Err(_) => false,
            };
            size_csv.push_str(&format!("{},{},{},{:.0},{:.0},{:.0}\n", width, len, ok, encode_us, render_us, decode_us));
            println!("  {}px {}B ok={} dec={:.0}us", width, len, ok, decode_us);
        }
    }

    // ---- optical robustness matrix ----------------------------------------
    let text = payload(64, 0xC0FFEE);
    let msg = nayr_encode_text(&enc, &text).unwrap();
    let base = nayr_render(&enc, &msg, 640).unwrap();
    let mut opt_csv = String::from("condition,trials,successes,success_rate\n");
    for (name, f) in conditions() {
        let mut ok = 0;
        for t in 0..5u64 {
            let mut c = f(&base);
            if name.starts_with("noise") {
                c = degrade::gaussian_noise(&c, if name == "noise8" { 8.0 } else if name == "noise16" { 16.0 } else { 24.0 }, 0x9000 + t);
            }
            if let Ok(m) = nayr_decode_frame(&dec, &c) {
                if m.content.payload == text.as_bytes() {
                    ok += 1;
                }
            }
        }
        opt_csv.push_str(&format!("{},{},{},{:.2}\n", name, 5, ok, ok as f64 / 5.0));
        println!("  {:10} {}/5", name, ok);
    }

    // ---- PNG path ---------------------------------------------------------
    let png = nayr_render_png(&enc, &msg, 800).unwrap();
    let png_ok = nayr_decode_frame_png(&dec, &png)
        .map(|m| m.content.payload == text.as_bytes())
        .unwrap_or(false);
    println!("  PNG encode+decode ok={} ({} bytes)", png_ok, png.len());

    // ---- timings ----------------------------------------------------------
    let mut enc_us = Vec::new();
    let mut dec_us = Vec::new();
    let mut render_us = Vec::new();
    for _ in 0..30 {
        let t0 = Instant::now();
        let m = nayr_encode_text(&enc, &text).unwrap();
        enc_us.push(t0.elapsed().as_secs_f64() * 1e6);
        let t1 = Instant::now();
        let c = nayr_render(&enc, &m, 640).unwrap();
        render_us.push(t1.elapsed().as_secs_f64() * 1e6);
        let t2 = Instant::now();
        let _ = nayr_decode_frame(&dec, &c).unwrap();
        dec_us.push(t2.elapsed().as_secs_f64() * 1e6);
    }
    let summary = format!(
        "{{\n  \"profile\": \"{}\",\n  \"frame_capacity_bytes\": {},\n  \"max_text_payload_bytes\": {},\n  \"payload_bits_per_cell\": {},\n  \"cells\": {},\n  \"encode_us_median\": {:.0},\n  \"render_us_median\": {:.0},\n  \"decode_us_median\": {:.0},\n  \"png_roundtrip_ok\": {}\n}}\n",
        P.name, P.frame_capacity(), max_payload, P.bits_per_cell, P.cells(),
        median(enc_us), median(render_us), median(dec_us), png_ok
    );
    fs::write(dir.join("phase-c-sizes.csv"), size_csv).expect("write sizes csv");
    fs::write(dir.join("phase-c-optical.csv"), opt_csv).expect("write optical csv");
    fs::write(dir.join("phase-c-summary.json"), &summary).expect("write summary");
    println!("{}", summary);
}
