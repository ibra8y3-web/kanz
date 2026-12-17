//! Design A - Geometric Constellation Field.
//!
//! Each payload cell carries a dot whose *displacement* from the cell centre
//! selects one of 16 constellation points (4 bits) and whose radius selects one
//! more bit: 5 bits per cell. Information lives in geometric relations
//! (dot-to-lattice offsets), not in a binary module pattern, so the symbol is
//! read by measuring a centroid instead of sampling a fixed pixel.

use crate::frame::{ProtoFrame, MARGIN};
use nayr_render::{Canvas, BLACK};
use nayr_vision::ops::bilinear;

pub const CONSTELLATION: [(f64, f64); 16] = [
    (-0.30, -0.30), (-0.10, -0.30), (0.10, -0.30), (0.30, -0.30),
    (-0.30, -0.10), (-0.10, -0.10), (0.10, -0.10), (0.30, -0.10),
    (-0.30, 0.10), (-0.10, 0.10), (0.10, 0.10), (0.30, 0.10),
    (-0.30, 0.30), (-0.10, 0.30), (0.10, 0.30), (0.30, 0.30),
];
pub const R_SMALL: f64 = 0.090;
pub const R_LARGE: f64 = 0.140;

#[derive(Debug, Clone, Copy)]
pub struct DesignA {
    pub frame: ProtoFrame,
    pub cols: u16,
    pub rows: u16,
}

impl DesignA {
    pub fn new(size: u16, cols: u16, rows: u16) -> Self {
        DesignA { frame: ProtoFrame::new(size), cols, rows }
    }

    pub fn bits(&self) -> usize {
        self.cols as usize * self.rows as usize * 5
    }

    pub fn capacity_bytes(&self) -> usize {
        self.bits() / 8
    }

    pub fn render(&self, payload: &[u8], width_px: u32) -> Canvas {
        let (mut canvas, cell) = self.frame.base_canvas(width_px);
        let (ox, oy) = self.frame.payload_origin();
        let mut bit = 0usize;
        for r in 0..self.rows {
            for c in 0..self.cols {
                if bit >= payload.len() * 8 {
                    break;
                }
                let mut v = 0u8;
                for _ in 0..5 {
                    // A partially filled last cell is padded with zero bits, so
                    // the encoder never silently drops the tail of the payload.
                    let byte = payload.get(bit / 8).copied().unwrap_or(0);
                    v = (v << 1) | ((byte >> (7 - bit % 8)) & 1);
                    bit += 1;
                }
                let (dx, dy) = CONSTELLATION[(v & 0x0F) as usize];
                let radius = if v & 0x10 != 0 { R_LARGE } else { R_SMALL };
                let (px, py) = self.frame.to_px(
                    cell,
                    ox + c as f64 + 0.5 + dx,
                    oy + r as f64 + 0.5 + dy,
                );
                canvas.fill_disc(px, py, radius * cell, BLACK);
            }
        }
        canvas
    }

    /// Decode a canonical (rectified) image with `ppc` pixels per cell.
    pub fn decode_canonical(&self, img: &Canvas, ppc: u32) -> Option<Vec<u8>> {
        let up = self.frame.upright(img, ppc);
        let img = &up;
        let (ox, oy) = self.frame.payload_origin();
        let cells = self.cols as usize * self.rows as usize;
        let mut bits = vec![0u8; cells * 5];
        let mut sums = Vec::with_capacity(cells);
        let mut offsets = Vec::with_capacity(cells);
        let sf = ppc as f64;
        for r in 0..self.rows {
            for c in 0..self.cols {
                let x = ox + c as f64;
                let y = oy + r as f64;
                let (sum, cx, cy) = measure(img, sf, x, y, ppc);
                sums.push(sum);
                offsets.push((cx - (x + 0.5), cy - (y + 0.5)));
            }
        }
        // Two-stage classification: first separate cells that carry ink from
        // empty cells, then split the inked cells into the two radius classes.
        // A single split collapses when most cells are empty (short payload),
        // which is exactly the kind of failure this prototype exists to find.
        let (ink_thr, radius_thr) = three_level_split(&sums);
        for idx in 0..cells {
            let (dx, dy) = offsets[idx];
            let mut best = (0usize, f64::MAX);
            for (i, (px, py)) in CONSTELLATION.iter().enumerate() {
                let d = (dx - px).powi(2) + (dy - py).powi(2);
                if d < best.1 {
                    best = (i, d);
                }
            }
            let mut v = best.0 as u8;
            if sums[idx] > radius_thr && sums[idx] > ink_thr {
                v |= 0x10;
            }
            for k in 0..5 {
                bits[idx * 5 + k] = (v >> (4 - k)) & 1;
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

fn measure(img: &Canvas, sf: f64, x: f64, y: f64, ppc: u32) -> (f64, f64, f64) {
    let margin = 0.05;
    let steps = ppc;
    let mut vals: Vec<f64> = Vec::with_capacity((steps * steps) as usize);
    for iy in 0..steps {
        for ix in 0..steps {
            let fx = x + margin + (1.0 - 2.0 * margin) * (ix as f64 + 0.5) / steps as f64;
            let fy = y + margin + (1.0 - 2.0 * margin) * (iy as f64 + 0.5) / steps as f64;
            let d = (255 - bilinear(img, fx * sf - 0.5, fy * sf - 0.5)) as f64 / 255.0;
            vals.push(d);
        }
    }
    // Per-cell background subtraction: a dim screen or sensor noise lifts the
    // whole cell, and a raw centroid would then drift to the cell centre.
    let mut sorted = vals.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let baseline = sorted[sorted.len() / 10];
    let mut sum = 0.0;
    let mut wx = 0.0;
    let mut wy = 0.0;
    let mut i = 0usize;
    for iy in 0..steps {
        for ix in 0..steps {
            let fx = x + margin + (1.0 - 2.0 * margin) * (ix as f64 + 0.5) / steps as f64;
            let fy = y + margin + (1.0 - 2.0 * margin) * (iy as f64 + 0.5) / steps as f64;
            let d = (vals[i] - baseline).max(0.0);
            sum += d;
            wx += d * fx;
            wy += d * fy;
            i += 1;
        }
    }
    if sum <= 1e-9 {
        (0.0, x + 0.5, y + 0.5)
    } else {
        (sum, wx / sum, wy / sum)
    }
}

/// Split cell ink sums into up to three levels: empty, small dot, large dot.
///
/// A single Otsu split is not enough here: with a short payload most cells are
/// empty, and with a full payload the interesting split is small-vs-large. Three
/// k-means centres handle both cases and degrade sensibly when one class is
/// missing.
pub fn three_level_split(values: &[f64]) -> (f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let min = values.iter().cloned().fold(f64::MAX, f64::min);
    let max = values.iter().cloned().fold(f64::MIN, f64::max);
    if max - min < 1e-9 {
        return (min, min);
    }
    let mut centers = [min, (min + max) / 2.0, max];
    for _ in 0..20 {
        let mut sums = [0.0f64; 3];
        let mut counts = [0usize; 3];
        for &v in values {
            let mut best = 0usize;
            let mut best_d = f64::MAX;
            for (i, c) in centers.iter().enumerate() {
                let d = (v - c).abs();
                if d < best_d {
                    best_d = d;
                    best = i;
                }
            }
            sums[best] += v;
            counts[best] += 1;
        }
        for i in 0..3 {
            if counts[i] > 0 {
                centers[i] = sums[i] / counts[i] as f64;
            }
        }
        centers.sort_by(|a, b| a.partial_cmp(b).unwrap());
    }
    let mid = |a: f64, b: f64| (a + b) / 2.0;
    let blank_exists = centers[0] < centers[2] * 0.3;
    if blank_exists {
        (mid(centers[0], centers[1]), mid(centers[1], centers[2]))
    } else {
        (0.0, mid(centers[0], centers[2]))
    }
}

pub fn otsu_split(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let max = values.iter().cloned().fold(f64::MIN, f64::max);
    if max <= 0.0 {
        return 0.0;
    }
    let bins = 96usize;
    let mut hist = vec![0u64; bins];
    for &v in values {
        let b = ((v / max) * (bins - 1) as f64).round() as usize;
        hist[b.min(bins - 1)] += 1;
    }
    let total = values.len() as f64;
    let sum: f64 = hist.iter().enumerate().map(|(i, &c)| i as f64 * c as f64).sum();
    let mut sum_b = 0.0;
    let mut w_b = 0.0;
    let mut best = -1.0;
    let mut best_bin = bins / 2;
    for i in 0..bins {
        w_b += hist[i] as f64;
        if w_b == 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f <= 0.0 {
            break;
        }
        sum_b += i as f64 * hist[i] as f64;
        let m_b = sum_b / w_b;
        let m_f = (sum - sum_b) / w_f;
        let between = w_b * w_f * (m_b - m_f) * (m_b - m_f);
        if between > best {
            best = between;
            best_bin = i;
        }
    }
    (best_bin as f64 + 0.5) / (bins - 1) as f64 * max
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::wrap;
    use crate::CANONICAL_PPC;

    #[test]
    fn clean_roundtrip() {
        let d = DesignA::new(38, 32, 32);
        let payload: Vec<u8> = (0..d.capacity_bytes()).map(|i| (i * 41 % 256) as u8).collect();
        let wire = wrap(&payload[..200]);
        let img = d.render(&wire, 600);
        let canon = d.frame.rectify_to_canonical(&img, CANONICAL_PPC).unwrap();
        let back = d.decode_canonical(&canon, CANONICAL_PPC).unwrap();
        assert_eq!(&back[..wire.len()], &wire[..]);
    }
}
