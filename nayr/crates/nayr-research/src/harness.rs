//! Measurement harness for the phase A comparison.
//!
//! Every number the authenticity report quotes comes from this code: each trial
//! renders a real image, applies a real image degradation, decodes it, and
//! compares the recovered payload with the original byte for byte.

use crate::design_a::DesignA;
use crate::design_b::DesignB;
use crate::design_c::DesignC;
use crate::wire::{unwrap, wrap};
use nayr_render::Canvas;
use nayr_vision::degrade;
use std::time::Instant;

pub const CANONICAL_PPC: u32 = 24;
/// All designs are rendered at the same physical size so density comparisons
/// are meaningful.
pub const RENDER_PX: u32 = 512;
pub const TRIALS: usize = 5;

pub enum Design {
    A(DesignA),
    B(DesignB),
    C(DesignC),
}

impl Design {
    pub fn name(&self) -> &'static str {
        match self {
            Design::A(_) => "A-constellation",
            Design::B(_) => "B-contour",
            Design::C(_) => "C-hybrid",
        }
    }

    pub fn capacity_bytes(&self) -> usize {
        match self {
            Design::A(d) => d.capacity_bytes(),
            Design::B(d) => d.capacity_bytes(),
            Design::C(d) => d.capacity_bytes(),
        }
    }

    /// Largest payload a full sequence can actually carry (frame headers and
    /// the prototype CRC wrapper come out of each frame's budget).
    pub fn usable_bytes(&self) -> usize {
        match self {
            Design::A(d) => d.capacity_bytes().saturating_sub(6),
            Design::B(d) => d.capacity_bytes().saturating_sub(6),
            Design::C(d) => (d.capacity_bytes_per_frame().saturating_sub(6)) * d.frames as usize,
        }
    }

    pub fn frames(&self) -> usize {
        match self {
            Design::C(d) => d.frames as usize,
            _ => 1,
        }
    }

    pub fn render(&self, payload: &[u8]) -> Vec<Canvas> {
        match self {
            Design::A(d) => vec![d.render(&wrap(payload), RENDER_PX)],
            Design::B(d) => vec![d.render(&wrap(payload), RENDER_PX)],
            Design::C(d) => {
                let per = d.capacity_bytes_per_frame().saturating_sub(6);
                let mut frames = Vec::new();
                for i in 0..d.frames {
                    let start = i as usize * per;
                    let end = ((i as usize + 1) * per).min(payload.len());
                    let chunk: &[u8] = if start < payload.len() { &payload[start..end] } else { &[][..] };
                    frames.push(d.render_frame(&wrap(chunk), i, RENDER_PX));
                }
                frames
            }
        }
    }

    pub fn decode(&self, image: &Canvas) -> Option<Vec<u8>> {
        match self {
            Design::A(d) => {
                let canon = d.frame.rectify_to_canonical(image, CANONICAL_PPC)?;
                let bytes = d.decode_canonical(&canon, CANONICAL_PPC)?;
                unwrap(&bytes)
            }
            Design::B(d) => {
                let canon = d.frame.rectify_to_canonical(image, CANONICAL_PPC)?;
                let bytes = d.decode_canonical(&canon, CANONICAL_PPC)?;
                unwrap(&bytes)
            }
            Design::C(d) => {
                let canon = d.frame.rectify_to_canonical(image, CANONICAL_PPC)?;
                let (_, bytes) = d.decode_canonical(&canon, CANONICAL_PPC)?;
                unwrap(&bytes)
            }
        }
    }

    pub fn decode_sequence(&self, images: &[Canvas]) -> Option<Vec<u8>> {
        match self {
            Design::C(d) => {
                let mut chunks: Vec<Option<Vec<u8>>> = vec![None; d.frames as usize];
                for img in images {
                    let canon = d.frame.rectify_to_canonical(img, CANONICAL_PPC)?;
                    let (index, bytes) = d.decode_canonical(&canon, CANONICAL_PPC)?;
                    let payload = unwrap(&bytes)?;
                    if index as usize >= chunks.len() {
                        return None;
                    }
                    chunks[index as usize] = Some(payload);
                }
                let mut out = Vec::new();
                for c in chunks {
                    out.extend_from_slice(&c?);
                }
                Some(out)
            }
            _ => self.decode(images.first()?),
        }
    }
}

#[derive(Clone)]
pub struct Condition {
    pub name: String,
}

impl Condition {
    pub fn apply(&self, img: &Canvas) -> Canvas {
        match self.name.as_str() {
            "clean" => img.clone(),
            "rot5" => degrade::rotate(img, 5.0, 255),
            "rot10" => degrade::rotate(img, 10.0, 255),
            "rot20" => degrade::rotate(img, 20.0, 255),
            "rot30" => degrade::rotate(img, 30.0, 255),
            "rot45" => degrade::rotate(img, 45.0, 255),
            "scale0.6" => degrade::scale(img, 0.6),
            "scale0.8" => degrade::scale(img, 0.8),
            "scale1.5" => degrade::scale(img, 1.5),
            "scale2.0" => degrade::scale(img, 2.0),
            "noise8" => degrade::gaussian_noise(img, 8.0, 0x51ED),
            "noise16" => degrade::gaussian_noise(img, 16.0, 0x51EE),
            "noise24" => degrade::gaussian_noise(img, 24.0, 0x51EF),
            "blur1" => degrade::blur(img, 1),
            "blur2" => degrade::blur(img, 2),
            "dim" => degrade::tone(img, 2.0, 0.55, 0.0),
            "bright" => degrade::tone(img, 0.55, 1.35, 0.0),
            "occlude5" => degrade::occlude(img, &[(0.30, 0.30, 0.70, 0.70)], 255),
            "occlude10" => degrade::occlude(img, &[(0.15, 0.35, 0.85, 0.65)], 255),
            "occlude20" => degrade::occlude(img, &[(0.10, 0.10, 0.90, 0.35)], 255),
            "persp3" => degrade::perspective(img, 0.03),
            "persp6" => degrade::perspective(img, 0.06),
            "motion5" => degrade::motion_blur(img, 5, 30.0),
            _ => img.clone(),
        }
    }
}

pub fn conditions() -> Vec<Condition> {
    [
        "clean", "rot5", "rot10", "rot20", "rot30", "rot45", "scale0.6", "scale0.8", "scale1.5", "scale2.0",
        "noise8", "noise16", "noise24", "blur1", "blur2", "dim", "bright", "occlude5", "occlude10",
        "occlude20", "persp3", "persp6", "motion5",
    ]
    .iter()
    .map(|s| Condition { name: s.to_string() })
    .collect()
}

#[derive(Debug, Clone)]
pub struct ConditionResult {
    pub condition: String,
    pub trials: usize,
    pub successes: usize,
}

impl ConditionResult {
    pub fn rate(&self) -> f64 {
        if self.trials == 0 {
            0.0
        } else {
            self.successes as f64 / self.trials as f64
        }
    }
}

#[derive(Debug, Clone)]
pub struct DesignReport {
    pub design: &'static str,
    pub capacity_bytes: usize,
    pub frames: usize,
    pub payload_used: usize,
    pub results: Vec<ConditionResult>,
    pub encode_us_median: f64,
    pub decode_us_median: f64,
}

impl DesignReport {
    pub fn mean_rate(&self) -> f64 {
        if self.results.is_empty() {
            0.0
        } else {
            self.results.iter().map(|r| r.rate()).sum::<f64>() / self.results.len() as f64
        }
    }

    pub fn worst_rate(&self) -> f64 {
        self.results.iter().map(|r| r.rate()).fold(1.0, f64::min)
    }
}

fn seeded_payload(len: usize, seed: u64) -> Vec<u8> {
    let mut state = seed | 1;
    (0..len)
        .map(|_| {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            (state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as u8
        })
        .collect()
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

pub fn measure(design: &Design, payload_bytes: usize) -> DesignReport {
    let cap = design.capacity_bytes();
    let used = payload_bytes.min(design.usable_bytes());
    let mut results = Vec::new();
    for cond in conditions() {
        let mut successes = 0;
        for t in 0..TRIALS {
            let payload = seeded_payload(used, 0xA11CE + t as u64 * 7919);
            let images = design.render(&payload);
            let degraded: Vec<Canvas> = images.iter().map(|i| cond.apply(i)).collect();
            let decoded = if design.frames() > 1 {
                design.decode_sequence(&degraded)
            } else {
                design.decode(&degraded[0])
            };
            if decoded.as_deref() == Some(payload.as_slice()) {
                successes += 1;
            }
        }
        results.push(ConditionResult { condition: cond.name.clone(), trials: TRIALS, successes });
    }

    let payload = seeded_payload(used, 0xDEADBEEF);
    let mut enc = Vec::new();
    let mut dec = Vec::new();
    for _ in 0..20 {
        let t0 = Instant::now();
        let images = design.render(&payload);
        enc.push(t0.elapsed().as_secs_f64() * 1e6);
        let t1 = Instant::now();
        let _ = design.decode(&images[0]);
        dec.push(t1.elapsed().as_secs_f64() * 1e6);
    }
    DesignReport {
        design: design.name(),
        capacity_bytes: cap,
        frames: design.frames(),
        payload_used: used,
        results,
        encode_us_median: median(enc),
        decode_us_median: median(dec),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_conditions_pass_for_every_design() {
        let designs = vec![
            Design::A(DesignA::new(38, 32, 32)),
            Design::B(DesignB::new(38, 180)),
            Design::C(DesignC::new(32, 24, 24, 3)),
        ];
        for d in designs {
            let payload = seeded_payload(30, 7);
            let images = d.render(&payload);
            let got = if d.frames() > 1 { d.decode_sequence(&images) } else { d.decode(&images[0]) };
            assert_eq!(got.as_deref(), Some(payload.as_slice()), "design {}", d.name());
        }
    }
}
