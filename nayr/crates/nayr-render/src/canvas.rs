//! 8-bit grayscale raster with anti-aliased primitives.
//!
//! Grayscale is deliberate: the NAYR static profile is monochrome, so the
//! renderer and the vision engine share one channel and there is no colour
//! conversion to disagree about.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub px: Vec<u8>,
}

pub const WHITE: u8 = 255;
pub const BLACK: u8 = 0;

impl Canvas {
    pub fn new(width: u32, height: u32, fill: u8) -> Canvas {
        Canvas { width, height, px: vec![fill; (width as usize) * (height as usize)] }
    }

    #[inline]
    pub fn get(&self, x: u32, y: u32) -> u8 {
        if x >= self.width || y >= self.height {
            return WHITE;
        }
        self.px[y as usize * self.width as usize + x as usize]
    }

    #[inline]
    pub fn set(&mut self, x: u32, y: u32, v: u8) {
        if x < self.width && y < self.height {
            let i = y as usize * self.width as usize + x as usize;
            self.px[i] = v;
        }
    }

    fn blend(&mut self, x: u32, y: u32, value: u8, coverage: f64) {
        if x >= self.width || y >= self.height || coverage <= 0.0 {
            return;
        }
        let c = coverage.min(1.0);
        let i = y as usize * self.width as usize + x as usize;
        let old = self.px[i] as f64;
        self.px[i] = (old * (1.0 - c) + value as f64 * c).round().clamp(0.0, 255.0) as u8;
    }

    /// Axis-aligned rectangle in pixel coordinates with exact area coverage.
    pub fn fill_rect(&mut self, x0: f64, y0: f64, x1: f64, y1: f64, value: u8) {
        let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let (y0, y1) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
        let xs = x0.floor().max(0.0) as u32;
        let xe = x1.ceil().min(self.width as f64) as u32;
        let ys = y0.floor().max(0.0) as u32;
        let ye = y1.ceil().min(self.height as f64) as u32;
        for y in ys..ye {
            let cy = ((y as f64 + 1.0).min(y1) - (y as f64).max(y0)).max(0.0);
            if cy <= 0.0 {
                continue;
            }
            for x in xs..xe {
                let cx = ((x as f64 + 1.0).min(x1) - (x as f64).max(x0)).max(0.0);
                if cx > 0.0 {
                    self.blend(x, y, value, cx * cy);
                }
            }
        }
    }

    /// Filled disc with 4x4 supersampling.
    pub fn fill_disc(&mut self, cx: f64, cy: f64, r: f64, value: u8) {
        if r <= 0.0 {
            return;
        }
        let xs = (cx - r).floor().max(0.0) as u32;
        let xe = ((cx + r).ceil() + 1.0).min(self.width as f64) as u32;
        let ys = (cy - r).floor().max(0.0) as u32;
        let ye = ((cy + r).ceil() + 1.0).min(self.height as f64) as u32;
        let r2 = r * r;
        const SS: u32 = 4;
        let inv = 1.0 / (SS as f64);
        for y in ys..ye {
            for x in xs..xe {
                let mut hits = 0u32;
                for sy in 0..SS {
                    for sx in 0..SS {
                        let px = x as f64 + (sx as f64 + 0.5) * inv;
                        let py = y as f64 + (sy as f64 + 0.5) * inv;
                        let dx = px - cx;
                        let dy = py - cy;
                        if dx * dx + dy * dy <= r2 {
                            hits += 1;
                        }
                    }
                }
                if hits > 0 {
                    self.blend(x, y, value, hits as f64 / (SS * SS) as f64);
                }
            }
        }
    }

    /// Mean brightness, used by tests and the quality estimator.
    pub fn mean(&self) -> f64 {
        if self.px.is_empty() {
            return 0.0;
        }
        self.px.iter().map(|&p| p as f64).sum::<f64>() / self.px.len() as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_coverage_is_exact() {
        let mut c = Canvas::new(4, 4, WHITE);
        c.fill_rect(1.0, 1.0, 2.0, 2.0, BLACK);
        assert_eq!(c.get(1, 1), 0);
        assert_eq!(c.get(0, 0), 255);
        // half-covered pixel
        let mut c = Canvas::new(4, 4, WHITE);
        c.fill_rect(1.5, 0.0, 2.0, 1.0, BLACK);
        assert_eq!(c.get(1, 0), 128);
        assert_eq!(c.get(2, 0), 255);
    }

    #[test]
    fn disc_area_approximates_pi_r2() {
        let mut c = Canvas::new(64, 64, WHITE);
        c.fill_disc(32.0, 32.0, 10.0, BLACK);
        let dark: f64 = c.px.iter().map(|&p| (255 - p) as f64 / 255.0).sum();
        let expected = std::f64::consts::PI * 100.0;
        assert!((dark - expected).abs() / expected < 0.02, "area {} vs {}", dark, expected);
    }

    #[test]
    fn clipping_is_safe() {
        let mut c = Canvas::new(8, 8, WHITE);
        c.fill_rect(-5.0, -5.0, 100.0, 100.0, BLACK);
        assert_eq!(c.get(0, 0), 0);
        assert_eq!(c.get(7, 7), 0);
        c.fill_disc(-10.0, -10.0, 3.0, BLACK);
        assert_eq!(c.get(0, 0), 0);
    }
}
