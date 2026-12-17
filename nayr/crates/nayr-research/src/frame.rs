//! The shared prototype frame: a solid border ring, orientation markers in the
//! gap ring, and a payload area. All three candidate designs use this frame so
//! the comparison measures the *payload encoding*, not detection luck.

use nayr_render::{Canvas, BLACK, WHITE};
use nayr_vision::ops::{detect_frame, rectify};

pub const BORDER: u16 = 1;
pub const GAP: u16 = 2;
pub const MARGIN: u16 = BORDER + GAP;
pub const QUIET: u16 = 2;

#[derive(Debug, Clone, Copy)]
pub struct ProtoFrame {
    /// Code area size in cells (square).
    pub size: u16,
}

impl ProtoFrame {
    pub fn new(size: u16) -> Self {
        ProtoFrame { size }
    }

    pub fn canvas_cells(&self) -> u16 {
        self.size + 2 * QUIET
    }

    pub fn payload_origin(&self) -> (f64, f64) {
        (MARGIN as f64, MARGIN as f64)
    }

    pub fn payload_size(&self) -> u16 {
        self.size - 2 * MARGIN
    }

    /// Render the frame decoration and return the canvas plus pixels per cell.
    pub fn base_canvas(&self, width_px: u32) -> (Canvas, f64) {
        let cells = self.canvas_cells() as u32;
        let ppc = (width_px / cells).max(3);
        let side = ppc * cells;
        let mut c = Canvas::new(side, side, WHITE);
        let cell = ppc as f64;
        let q = QUIET as f64;
        let s = self.size as f64;
        let x0 = q * cell;
        let y0 = q * cell;
        let x1 = (q + s) * cell;
        let y1 = (q + s) * cell;
        c.fill_rect(x0, y0, x1, y0 + cell, BLACK);
        c.fill_rect(x0, y1 - cell, x1, y1, BLACK);
        c.fill_rect(x0, y0, x0 + cell, y1, BLACK);
        c.fill_rect(x1 - cell, y0, x1, y1, BLACK);
        c.fill_rect((q + 1.0) * cell, (q + 1.0) * cell, (q + 3.0) * cell, (q + 3.0) * cell, BLACK);
        c.fill_rect((q + s - 2.0) * cell, (q + 1.0) * cell, (q + s - 1.0) * cell, (q + 2.0) * cell, BLACK);
        c.fill_rect((q + 1.0) * cell, (q + s - 2.0) * cell, (q + 2.0) * cell, (q + s - 1.0) * cell, BLACK);
        (c, cell)
    }

    /// Rectify a capture to a canonical image with `ppc` pixels per cell.
    pub fn rectify_to_canonical(&self, img: &Canvas, ppc: u32) -> Option<Canvas> {
        let det = detect_frame(img).ok()?;
        let side = self.size as u32 * ppc;
        Some(rectify(img, &det.quad, side, side))
    }

    /// Map a point in cell units (code-area coordinates) to a canvas pixel.
    pub fn to_px(&self, cell: f64, x: f64, y: f64) -> (f64, f64) {
        ((QUIET as f64 + x) * cell, (QUIET as f64 + y) * cell)
    }

    /// Logical cell coordinate -> canonical image cell coordinate for rotation
    /// hypothesis `k` (k = number of 90 degree clockwise turns the capture has).
    pub fn rotate_cell(&self, x: f64, y: f64, k: u8) -> (f64, f64) {
        let w = self.size as f64;
        match k & 3 {
            0 => (x, y),
            1 => (w - y, x),
            2 => (w - x, w - y),
            _ => (y, w - x),
        }
    }

    fn marker_darkness(&self, canon: &Canvas, ppc: u32, k: u8, x: f64, y: f64, size: f64) -> f64 {
        let steps = 6u32;
        let mut sum = 0.0;
        let mut n = 0.0;
        for iy in 0..steps {
            for ix in 0..steps {
                let fx = x + size * (ix as f64 + 0.5) / steps as f64;
                let fy = y + size * (iy as f64 + 0.5) / steps as f64;
                let (rx, ry) = self.rotate_cell(fx, fy, k);
                let px = (rx * ppc as f64) as u32;
                let py = (ry * ppc as f64) as u32;
                sum += (255 - canon.get(px, py)) as f64 / 255.0;
                n += 1.0;
            }
        }
        sum / n
    }

    /// Which of the four 90-degree rotations makes the capture upright, decided
    /// by the orientation markers (2x2 block top-left, single dots top-right and
    /// bottom-left, nothing bottom-right).
    pub fn choose_rotation(&self, canon: &Canvas, ppc: u32) -> u8 {
        let w = self.size as f64;
        let mut best = (0u8, f64::MIN);
        for k in 0..4u8 {
            let tl = self.marker_darkness(canon, ppc, k, 1.0, 1.0, 2.0);
            let tr = self.marker_darkness(canon, ppc, k, w - 2.0, 1.0, 1.0);
            let bl = self.marker_darkness(canon, ppc, k, 1.0, w - 2.0, 1.0);
            let br = self.marker_darkness(canon, ppc, k, w - 2.0, w - 2.0, 1.0);
            let score = tl + tr + bl - br;
            if score > best.1 {
                best = (k, score);
            }
        }
        best.0
    }

    /// Rotate a canonical capture so the frame is upright.
    pub fn upright(&self, canon: &Canvas, ppc: u32) -> Canvas {
        let k = self.choose_rotation(canon, ppc);
        if k == 0 {
            return canon.clone();
        }
        let n = self.size as u32 * ppc;
        let mut out = Canvas::new(n, n, 255);
        for y in 0..n {
            for x in 0..n {
                let (sx, sy) = match k {
                    1 => (n - 1 - y, x),
                    2 => (n - 1 - x, n - 1 - y),
                    _ => (y, n - 1 - x),
                };
                out.set(x, y, canon.get(sx, sy));
            }
        }
        out
    }
}
