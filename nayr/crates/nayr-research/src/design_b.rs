//! Design B - Continuous Contour Representation.
//!
//! The payload is one continuous closed curve. At N equally spaced angles the
//! curve's radius takes one of four levels, so each angle carries 2 bits. The
//! information is the *shape* of the contour: a decoder measures where the ink
//! crosses each ray, which is a different read-out principle from a module
//! grid, and it is naturally insensitive to scale and to how thick the stroke
//! renders.

use crate::frame::{ProtoFrame, MARGIN};
use nayr_render::{Canvas, BLACK};
use nayr_vision::ops::bilinear;

pub const LEVELS: usize = 4;
pub const STROKE: f64 = 0.07;

#[derive(Debug, Clone, Copy)]
pub struct DesignB {
    pub frame: ProtoFrame,
    pub angles: usize,
}

impl DesignB {
    pub fn new(size: u16, angles: usize) -> Self {
        DesignB { frame: ProtoFrame::new(size), angles }
    }

    pub fn bits(&self) -> usize {
        self.angles * 2
    }

    pub fn capacity_bytes(&self) -> usize {
        self.bits() / 8
    }

    fn geometry(&self) -> (f64, f64, f64, f64) {
        let (ox, oy) = self.frame.payload_origin();
        let half = self.frame.payload_size() as f64 / 2.0;
        let cx = ox + half;
        let cy = oy + half;
        let r_min = half * 0.30;
        let r_max = half * 0.92;
        (cx, cy, r_min, r_max)
    }

    pub fn render(&self, payload: &[u8], width_px: u32) -> Canvas {
        let (mut canvas, cell) = self.frame.base_canvas(width_px);
        let (cx, cy, r_min, r_max) = self.geometry();
        let step = (r_max - r_min) / (LEVELS - 1) as f64;
        let mut radii = Vec::with_capacity(self.angles);
        let mut bit = 0usize;
        for _ in 0..self.angles {
            let mut v = 0usize;
            for _ in 0..2 {
                let byte = payload.get(bit / 8).copied().unwrap_or(0);
                v = (v << 1) | ((byte >> (7 - bit % 8)) & 1) as usize;
                bit += 1;
            }
            radii.push(r_min + step * v as f64);
        }
        // Draw the closed polyline as a chain of discs so the stroke is continuous.
        for i in 0..self.angles {
            let a0 = i as f64 / self.angles as f64 * std::f64::consts::TAU;
            let a1 = (i + 1) as f64 / self.angles as f64 * std::f64::consts::TAU;
            let p0 = (cx + radii[i] * a0.cos(), cy + radii[i] * a0.sin());
            let p1 = (cx + radii[(i + 1) % self.angles] * a1.cos(), cy + radii[(i + 1) % self.angles] * a1.sin());
            let steps = 6;
            for k in 0..=steps {
                let t = k as f64 / steps as f64;
                let x = p0.0 + (p1.0 - p0.0) * t;
                let y = p0.1 + (p1.1 - p0.1) * t;
                let (px, py) = self.frame.to_px(cell, x, y);
                canvas.fill_disc(px, py, STROKE * cell, BLACK);
            }
        }
        canvas
    }

    pub fn decode_canonical(&self, img: &Canvas, ppc: u32) -> Option<Vec<u8>> {
        let up = self.frame.upright(img, ppc);
        let img = &up;
        let (cx, cy, r_min, r_max) = self.geometry();
        let sf = ppc as f64;
        let step = (r_max - r_min) / (LEVELS - 1) as f64;
        let mut bits = vec![0u8; self.bits()];
        for i in 0..self.angles {
            let a = i as f64 / self.angles as f64 * std::f64::consts::TAU;
            // Scan outwards and remember the last radius that carries ink.
            let mut last = None;
            let mut r = r_min - step * 0.5;
            while r <= r_max + step * 0.6 {
                let x = cx + r * a.cos();
                let y = cy + r * a.sin();
                let d = ink(img, sf, x, y);
                if d > 0.5 {
                    last = Some(r);
                }
                r += 0.02;
            }
            let r = last? - STROKE * 0.5;
            let level = (((r - r_min) / step).round() as isize).clamp(0, LEVELS as isize - 1) as usize;
            for k in 0..2 {
                bits[i * 2 + k] = ((level >> (1 - k)) & 1) as u8;
            }
        }
        let mut out = vec![0u8; bits.len() / 8];
        for (i, b) in bits.iter().enumerate() {
            if *b != 0 {
                out[i / 8] |= 1 << (7 - i % 8);
            }
        }
        Some(out)
    }
}

fn ink(img: &Canvas, sf: f64, x: f64, y: f64) -> f64 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let px = (x + dx as f64 * 0.02) * sf;
            let py = (y + dy as f64 * 0.02) * sf;
            sum += (255 - bilinear(img, px - 0.5, py - 0.5)) as f64 / 255.0;
            n += 1.0;
        }
    }
    sum / n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::wrap;
    use crate::CANONICAL_PPC;

    #[test]
    fn clean_roundtrip() {
        let d = DesignB::new(38, 180);
        let payload: Vec<u8> = (0..d.capacity_bytes() - 6).map(|i| (i * 29 % 256) as u8).collect();
        let wire = wrap(&payload);
        let img = d.render(&wire, 600);
        let canon = d.frame.rectify_to_canonical(&img, CANONICAL_PPC).unwrap();
        let back = d.decode_canonical(&canon, CANONICAL_PPC).unwrap();
        assert_eq!(&back[..wire.len()], &wire[..]);
    }
}
