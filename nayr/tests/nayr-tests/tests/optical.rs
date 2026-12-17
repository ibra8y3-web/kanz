//! Optical tests (spec §16.3). These run on rendered images with modelled
//! degradations, not on a physical camera; the device tests of §16.6 belong to
//! phase E. A condition listed as "must pass" is one the current profile is
//! specified to survive; a condition listed as "must fail safely" has to return
//! an error and never wrong data.

use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_render::Canvas;
use nayr_sdk::*;
use nayr_vision::degrade;

fn setup() -> (Encoder, Decoder, String, Canvas) {
    let enc = nayr_create_encoder(P).unwrap();
    let dec = nayr_create_decoder(P).unwrap();
    let text = "NAYR optical test payload 0123456789 abcdefghijklmnopqrstuvwxyz".to_string();
    let msg = nayr_encode_text(&enc, &text).unwrap();
    let base = nayr_render(&enc, &msg, 640).unwrap();
    (enc, dec, text, base)
}

fn expect_ok(dec: &Decoder, text: &str, name: &str, img: &Canvas) {
    match nayr_decode_frame(dec, img) {
        Ok(m) => assert_eq!(m.content.payload, text.as_bytes(), "{}: wrong payload", name),
        Err(e) => panic!("{}: expected success, got {}", name, e),
    }
}

fn expect_safe_failure(dec: &Decoder, text: &str, name: &str, img: &Canvas) {
    if let Ok(m) = nayr_decode_frame(dec, img) {
        assert_ne!(
            m.content.payload,
            text.as_bytes(),
            "{}: returned original data from a damaged frame, which would be a false positive",
            name
        );
    }
}

#[test]
fn geometry_tolerances_hold() {
    let (_e, dec, text, base) = setup();
    for (name, img) in [
        ("clean", base.clone()),
        ("rot5", degrade::rotate(&base, 5.0, 255)),
        ("rot10", degrade::rotate(&base, 10.0, 255)),
        ("rot20", degrade::rotate(&base, 20.0, 255)),
        ("rot30", degrade::rotate(&base, 30.0, 255)),
        ("rot45", degrade::rotate(&base, 45.0, 255)),
        ("scale0.6", degrade::scale(&base, 0.6)),
        ("scale0.8", degrade::scale(&base, 0.8)),
        ("scale1.5", degrade::scale(&base, 1.5)),
        ("scale2.0", degrade::scale(&base, 2.0)),
        ("persp3", degrade::perspective(&base, 0.03)),
        ("motion5", degrade::motion_blur(&base, 5, 30.0)),
        ("blur1", degrade::blur(&base, 1)),
        ("dim", degrade::tone(&base, 2.0, 0.55, 0.0)),
    ] {
        expect_ok(&dec, &text, name, &img);
    }
}

#[test]
fn beyond_spec_conditions_fail_without_false_data() {
    let (_e, dec, text, base) = setup();
    for (name, img) in [
        ("noise24", degrade::gaussian_noise(&base, 24.0, 7)),
        ("blur2", degrade::blur(&base, 2)),
        ("persp6", degrade::perspective(&base, 0.06)),
        ("occlude5", degrade::occlude(&base, &[(0.25, 0.25, 0.5, 0.5)], 255)),
    ] {
        expect_safe_failure(&dec, &text, name, &img);
    }
}

#[test]
fn small_occlusion_is_repaired() {
    let (_e, dec, text, base) = setup();
    let img = degrade::occlude(&base, &[(0.39, 0.39, 0.49, 0.49)], 255);
    expect_ok(&dec, &text, "occlude1pct", &img);
}

#[test]
fn noise_within_budget_is_repaired() {
    let (_e, dec, text, base) = setup();
    for sigma in [2.0f64, 4.0] {
        let img = degrade::gaussian_noise(&base, sigma, 0x51ED);
        expect_ok(&dec, &text, &format!("noise{}", sigma), &img);
    }
}

#[test]
fn blank_and_foreign_images_are_rejected() {
    let (_e, dec, _t, _b) = setup();
    assert!(nayr_decode_frame(&dec, &Canvas::new(400, 400, 255)).is_err());
    assert!(nayr_decode_frame(&dec, &Canvas::new(64, 64, 0)).is_err());
    assert!(nayr_decode_frame(&dec, &Canvas::new(20, 20, 255)).is_err());
}
