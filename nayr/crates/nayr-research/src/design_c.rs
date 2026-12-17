//! Design C - Hybrid Spatial-Temporal Representation.
//!
//! Each frame is a coarser constellation grid (4 bits per cell, no radius bit)
//! plus an 8-cell frame-identity band. A message is split across several frames
//! that a screen cycles through, so capacity grows with time instead of area,
//! and the frame band lets a receiver order frames that arrive out of order.

use crate::design_a::CONSTELLATION;
use crate::frame::{ProtoFrame, MARGIN};
use nayr_render::{Canvas, BLACK};
use nayr_vision::ops::bilinear;

pub const FRAME_BAND_BITS: usize = 8;

#[derive(Debug, Clone, Copy)]
pub struct DesignC {
    pub frame: ProtoFrame,
    pub cols: u16,
    pub rows: u16,
    pub frames: u8,
}

impl DesignC {
    pub fn new(size: u16, cols: u16, rows: u16, frames: u8) -> Self {
        DesignC { frame: ProtoFrame::new(size), cols, rows, frames }
    }

    pub fn bits_per_frame(&self) -> usize {
        self.cols as usize * self.rows as usize * 4
    }

    pub fn capacity_bytes_per_frame(&self) -> usize {
        self.bits_per_frame() / 8
    }

    pub fn capacity_bytes(&self) -> usize {
        self.capacity_bytes_per_frame() * self.frames as usize
    }

    /// Render frame `index` of `self.frames`, carrying `chunk`.
    pub fn render_frame(&self, chunk: &[u8], index: u8, width_px: u32) -> Canvas {
        let (mut canvas, cell) = self.frame.base_canvas(width_px);
        let (ox, oy) = self.frame.payload_origin();
        // frame identity band: 8 cells immediately above the payload grid
        let band_y = oy - 1.0;
        let id_word = ((self.frames & 0x0F) as u16) << 4 | (index & 0x0F) as u16;
        for b in 0..FRAME_BAND_BITS {
            if (id_word >> (7 - b)) & 1 != 0 {
                let (px, py) = self.frame.to_px(cell, ox + b as f64, band_y);
                canvas.fill_rect(px, py, px + cell, py + cell, BLACK);
            }
        }
        let mut bit = 0usize;
        for r in 0..self.rows {
            for c in 0..self.cols {
                if bit >= chunk.len() * 8 {
                    break;
                }
                let mut v = 0u8;
                for _ in 0..4 {
                    let byte = chunk.get(bit / 8).copied().unwrap_or(0);
                    v = (v << 1) | ((byte >> (7 - bit % 8)) & 1);
                    bit += 1;
                }
                let (dx, dy) = CONSTELLATION[v as usize];
                let (px, py) = self.frame.to_px(cell, ox + c as f64 + 0.5 + dx, oy + r as f64 + 0.5 + dy);
                canvas.fill_disc(px, py, 0.10 * cell, BLACK);
            }
        }
        canvas
    }

    pub fn decode_canonical(&self, img: &Canvas, ppc: u32) -> Option<(u8, Vec<u8>)> {
        let up = self.frame.upright(img, ppc);
        let img = &up;
        let sf = ppc as f64;
        let (ox, oy) = self.frame.payload_origin();
        // frame identity
        let band_y = oy - 1.0;
        let mut id_word = 0u16;
        for b in 0..FRAME_BAND_BITS {
            let d = cell_dark(img, sf, ox + b as f64, band_y);
            id_word = (id_word << 1) | if d > 0.5 { 1 } else { 0 };
        }
        let frames = (id_word >> 4) as u8;
        let index = (id_word & 0x0F) as u8;
        if frames != self.frames || index >= frames {
            return None;
        }
        let mut bits = vec![0u8; self.bits_per_frame()];
        for r in 0..self.rows {
            for c in 0..self.cols {
                let x = ox + c as f64;
                let y = oy + r as f64;
                let (mut sum, mut wx, mut wy) = (0.0, 0.0, 0.0);
                let steps = ppc;
                let margin = 0.05;
                for iy in 0..steps {
                    for ix in 0..steps {
                        let fx = x + margin + (1.0 - 2.0 * margin) * (ix as f64 + 0.5) / steps as f64;
                        let fy = y + margin + (1.0 - 2.0 * margin) * (iy as f64 + 0.5) / steps as f64;
                        let d = (255 - bilinear(img, fx * sf - 0.5, fy * sf - 0.5)) as f64 / 255.0;
                        sum += d;
                        wx += d * fx;
                        wy += d * fy;
                    }
                }
                let (dx, dy) = if sum > 1e-9 { (wx / sum - (x + 0.5), wy / sum - (y + 0.5)) } else { (0.0, 0.0) };
                let mut best = (0usize, f64::MAX);
                for (i, (px, py)) in CONSTELLATION.iter().enumerate() {
                    let d = (dx - px).powi(2) + (dy - py).powi(2);
                    if d < best.1 {
                        best = (i, d);
                    }
                }
                let idx = (r as usize * self.cols as usize + c as usize) * 4;
                for k in 0..4 {
                    bits[idx + k] = ((best.0 >> (3 - k)) & 1) as u8;
                }
            }
        }
        let mut out = vec![0u8; bits.len() / 8];
        for (i, b) in bits.iter().enumerate() {
            if *b != 0 {
                out[i / 8] |= 1 << (7 - i % 8);
            }
        }
        Some((index, out))
    }
}

fn cell_dark(img: &Canvas, sf: f64, x: f64, y: f64) -> f64 {
    let mut sum = 0.0;
    let mut n = 0.0;
    for iy in 0..6 {
        for ix in 0..6 {
            let fx = x + 0.2 + 0.6 * (ix as f64 + 0.5) / 6.0;
            let fy = y + 0.2 + 0.6 * (iy as f64 + 0.5) / 6.0;
            sum += (255 - bilinear(img, fx * sf - 0.5, fy * sf - 0.5)) as f64 / 255.0;
            n += 1.0;
        }
    }
    sum / n
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CANONICAL_PPC;

    #[test]
    fn frame_identity_and_payload() {
        let d = DesignC::new(32, 24, 24, 3);
        let chunk: Vec<u8> = (0..d.capacity_bytes_per_frame()).map(|i| (i * 13 % 256) as u8).collect();
        for index in 0..3u8 {
            let img = d.render_frame(&chunk, index, 600);
            let canon = d.frame.rectify_to_canonical(&img, CANONICAL_PPC).unwrap();
            let (got_index, data) = d.decode_canonical(&canon, CANONICAL_PPC).unwrap();
            assert_eq!(got_index, index);
            assert_eq!(&data[..chunk.len()], &chunk[..]);
        }
    }
}
