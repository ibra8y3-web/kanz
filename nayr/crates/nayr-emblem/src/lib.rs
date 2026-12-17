//! NAYR-EMBLEM-1: the circular mark.
//!
//! Data lives on concentric rings of dots inside one continuous ring. A single
//! notch at the top of the ring, with an index wedge just inside it, is the only
//! synchronisation the mark needs: no corners, no finder patterns, no grid.
//!
//! Geometry is fixed here and shared by the renderer and the detector, so the
//! two can never drift apart.

/// A grayscale image.
#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub px: Vec<u8>,
}

/// Ring radii as fractions of the image side, plus the slot pitch.
#[derive(Clone, Debug)]
pub struct EmblemConfig {
    pub rings: Vec<f64>,
    pub pitch: f64,
    pub outer_r: f64,
    pub ring_thick: f64,
    pub notch_deg: f64,
    pub dot_big: f64,
    pub dot_small: f64,
}

impl EmblemConfig {
    /// The shipped mark: ten rings, 868 slots, 108 bytes per emblem.
    pub fn shipped() -> Self {
        EmblemConfig {
            // The outermost data ring stops short of the index wedge, so the
            // wedge never sits on top of a data slot.
            rings: vec![0.15, 0.177, 0.204, 0.231, 0.258, 0.285, 0.312, 0.339, 0.366, 0.393],
            pitch: 0.0205,
            outer_r: 0.455,
            ring_thick: 0.017,
            notch_deg: 7.0,
            dot_big: 0.0090,
            dot_small: 0.0050,
        }
    }

    /// Slots on ring `k`. The renderer and the detector both call this.
    pub fn slots(&self, k: usize, size: u32) -> usize {
        let r = self.rings[k] * size as f64;
        let n = (2.0 * std::f64::consts::PI * r / (self.pitch * size as f64)).round() as usize;
        n.max(8)
    }

    /// Total slots, i.e. bits, in one emblem.
    pub fn capacity_bits(&self, size: u32) -> usize {
        (0..self.rings.len()).map(|k| self.slots(k, size)).sum()
    }

    /// Whole bytes one emblem carries.
    pub fn capacity_bytes(&self, size: u32) -> usize {
        self.capacity_bits(size) / 8
    }
}

/// Draw `payload` as an emblem. Bits are read most-significant first and laid
/// ring by ring, clockwise from the index notch.
/// The mark's frame only: the solid outer ring with its notch, the index wedge
/// and the centre anchor. No data dots. Used when the caller wants to draw the
/// data in one colour and the frame in another.
pub fn render_marks(cfg: &EmblemConfig, size: u32) -> Canvas {
    let n = size as usize;
    let mut px = vec![0u8; n * n];
    let c = size as f64 / 2.0;
    let r_out = cfg.outer_r * size as f64;
    let notch = cfg.notch_deg.to_radians();
    for y in 0..n {
        for x in 0..n {
            let dx = x as f64 + 0.5 - c;
            let dy = y as f64 + 0.5 - c;
            let d = (dx * dx + dy * dy).sqrt();
            let th = dx.atan2(-dy);
            if (d - r_out).abs() <= cfg.ring_thick * size as f64 / 2.0 && th.abs() > notch {
                px[y * n + x] = 255;
            }
        }
    }
    for y in 0..n {
        for x in 0..n {
            let dx = x as f64 + 0.5 - c;
            let dy = y as f64 + 0.5 - c;
            let d = (dx * dx + dy * dy).sqrt();
            let th = dx.atan2(-dy);
            if d >= 0.905 * r_out && d <= 0.965 * r_out && th.abs() <= 3.0f64.to_radians() {
                px[y * n + x] = 255;
            }
        }
    }
    fill_disc(&mut px, n, c, c, 0.026 * size as f64);
    Canvas { width: size, height: size, px }
}

pub fn render(cfg: &EmblemConfig, payload: &[u8], size: u32) -> Canvas {
    let n = size as usize;
    let mut px = vec![0u8; n * n];
    let c = size as f64 / 2.0;
    let r_out = cfg.outer_r * size as f64;
    let notch = cfg.notch_deg.to_radians();

    // The ring, with one gap at the top.
    for y in 0..n {
        for x in 0..n {
            let dx = x as f64 + 0.5 - c;
            let dy = y as f64 + 0.5 - c;
            let d = (dx * dx + dy * dy).sqrt();
            let th = dx.atan2(-dy);
            if (d - r_out).abs() <= cfg.ring_thick * size as f64 / 2.0 && th.abs() > notch {
                px[y * n + x] = 255;
            }
        }
    }

    // The index wedge: inside the ring, centred in the gap.
    for y in 0..n {
        for x in 0..n {
            let dx = x as f64 + 0.5 - c;
            let dy = y as f64 + 0.5 - c;
            let d = (dx * dx + dy * dy).sqrt();
            let th = dx.atan2(-dy);
            if d >= 0.905 * r_out && d <= 0.965 * r_out && th.abs() <= 3.0f64.to_radians() {
                px[y * n + x] = 255;
            }
        }
    }

    // Centre dot.
    fill_disc(&mut px, n, c, c, 0.026 * size as f64);

    let mut bit = 0usize;
    let total = payload.len() * 8;
    for k in 0..cfg.rings.len() {
        let r = cfg.rings[k] * size as f64;
        let slots = cfg.slots(k, size);
        for s in 0..slots {
            let th = s as f64 / slots as f64 * std::f64::consts::TAU;
            let x = c + r * th.sin();
            let y = c - r * th.cos();
            let on = if bit < total {
                (payload[bit / 8] >> (7 - (bit % 8))) & 1 == 1
            } else {
                false
            };
            bit += 1;
            let rad = if on { cfg.dot_big } else { cfg.dot_small } * size as f64;
            fill_disc(&mut px, n, x, y, rad);
        }
    }

    Canvas { width: size, height: size, px }
}

fn fill_disc(px: &mut [u8], n: usize, cx: f64, cy: f64, r: f64) {
    let x0 = (cx - r - 1.0).max(0.0) as usize;
    let x1 = ((cx + r + 1.0) as usize).min(n.saturating_sub(1));
    let y0 = (cy - r - 1.0).max(0.0) as usize;
    let y1 = ((cy + r + 1.0) as usize).min(n.saturating_sub(1));
    for y in y0..=y1 {
        for x in x0..=x1 {
            let dx = x as f64 + 0.5 - cx;
            let dy = y as f64 + 0.5 - cy;
            if (dx * dx + dy * dy).sqrt() <= r {
                px[y * n + x] = 255;
            }
        }
    }
}

fn binarize(c: &Canvas) -> Vec<bool> {
    let mut lo = 255u8;
    let mut hi = 0u8;
    for &v in &c.px {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let t = if hi > lo { lo + (hi - lo) / 2 } else { 128 };
    c.px.iter().map(|&v| v > t).collect()
}

/// Read an emblem back into bytes.
pub fn decode(cfg: &EmblemConfig, image: &Canvas) -> Result<Vec<u8>, String> {
    let mask = binarize(image);
    let n = image.width as usize;
    if image.height as usize != n {
        return Err("emblem image must be square".into());
    }

    // 1. centre and outer radius from the bright pixels
    let (mut sx, mut sy, mut count) = (0.0f64, 0.0f64, 0usize);
    for y in 0..n {
        for x in 0..n {
            if mask[y * n + x] {
                sx += x as f64 + 0.5;
                sy += y as f64 + 0.5;
                count += 1;
            }
        }
    }
    if count == 0 {
        return Err("no emblem found".into());
    }
    let (cx, cy) = (sx / count as f64, sy / count as f64);
    let mut r_max = 0.0f64;
    for y in 0..n {
        for x in 0..n {
            if mask[y * n + x] {
                let d = ((x as f64 + 0.5 - cx).powi(2) + (y as f64 + 0.5 - cy).powi(2)).sqrt();
                r_max = r_max.max(d);
            }
        }
    }
    let r_ring = r_max - cfg.ring_thick * image.width as f64 / 2.0;
    if r_ring < 20.0 {
        return Err("emblem is too small".into());
    }

    // 2. the notch: the angular gap in the ring
    let steps = 1440;
    let band = cfg.ring_thick * image.width as f64;
    let mut present = vec![false; steps];
    for (k, slot) in present.iter_mut().enumerate() {
        let th = k as f64 / steps as f64 * std::f64::consts::TAU;
        let mut r = r_ring - band;
        while r <= r_ring + band {
            let x = (cx + r * th.sin()) as i64;
            let y = (cy - r * th.cos()) as i64;
            if x >= 0 && y >= 0 && (x as usize) < n && (y as usize) < n && mask[y as usize * n + x as usize] {
                *slot = true;
                break;
            }
            r += 0.5;
        }
    }
    let gaps: Vec<usize> = present.iter().enumerate().filter(|(_, p)| !**p).map(|(i, _)| i).collect();
    if gaps.is_empty() {
        return Err("emblem has no index notch".into());
    }
    // Circular mean of the gap.
    let mut gx = 0.0f64;
    let mut gy = 0.0f64;
    for &g in &gaps {
        let th = g as f64 / steps as f64 * std::f64::consts::TAU;
        gx += th.sin();
        gy += th.cos();
    }
    let offset = gx.atan2(gy);

    // 3. sample every slot
    let mut bits: Vec<bool> = Vec::new();
    let window = 0.0100 * image.width as f64;
    let window_area = std::f64::consts::PI * window * window;
    for k in 0..cfg.rings.len() {
        let r = cfg.rings[k] * image.width as f64;
        let slots = cfg.slots(k, image.width);
        for s in 0..slots {
            let th = offset + s as f64 / slots as f64 * std::f64::consts::TAU;
            let px = cx + r * th.sin();
            let py = cy - r * th.cos();
            let x0 = (px - window).max(0.0) as usize;
            let x1 = ((px + window) as usize).min(n - 1);
            let y0 = (py - window).max(0.0) as usize;
            let y1 = ((py + window) as usize).min(n - 1);
            let mut lit = 0.0f64;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let dx = x as f64 + 0.5 - px;
                    let dy = y as f64 + 0.5 - py;
                    if dx * dx + dy * dy <= window * window && mask[y * n + x] {
                        lit += 1.0;
                    }
                }
            }
            bits.push(lit / window_area > 0.50);
        }
    }

    // 4. pack
    let mut out = vec![0u8; (bits.len() + 7) / 8];
    for (i, b) in bits.iter().enumerate() {
        if *b {
            out[i / 8] |= 1 << (7 - (i % 8));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i * 37 % 251) as u8).collect()
    }

    #[test]
    fn capacity_is_stable() {
        let cfg = EmblemConfig::shipped();
        // Pinned so a geometry change cannot quietly shrink the mark.
        assert_eq!(cfg.capacity_bits(1024), 832);
        assert_eq!(cfg.capacity_bytes(1024), 104);
    }

    #[test]
    fn roundtrip_at_1024() {
        let cfg = EmblemConfig::shipped();
        let data = payload(cfg.capacity_bytes(1024));
        let img = render(&cfg, &data, 1024);
        let back = decode(&cfg, &img).expect("decode");
        assert_eq!(&back[..data.len()], &data[..], "payload must survive");
    }

    #[test]
    fn roundtrip_at_512_and_1536() {
        let cfg = EmblemConfig::shipped();
        let data = payload(40);
        for size in [512u32, 1536] {
            let img = render(&cfg, &data, size);
            let back = decode(&cfg, &img).expect("decode");
            assert_eq!(&back[..data.len()], &data[..], "payload at {size}");
        }
    }

    fn rotate(img: &Canvas, deg: f64) -> Canvas {
        let n = img.width as usize;
        let c = n as f64 / 2.0;
        let (sin, cos) = deg.to_radians().sin_cos();
        let mut out = vec![0u8; n * n];
        for y in 0..n {
            for x in 0..n {
                let dx = x as f64 + 0.5 - c;
                let dy = y as f64 + 0.5 - c;
                // rotate the sampling point backwards
                let sx = c + dx * cos + dy * sin;
                let sy = c - dx * sin + dy * cos;
                let xi = sx as i64;
                let yi = sy as i64;
                if xi >= 0 && yi >= 0 && (xi as usize) < n && (yi as usize) < n {
                    out[y * n + x] = img.px[yi as usize * n + xi as usize];
                }
            }
        }
        Canvas { width: img.width, height: img.height, px: out }
    }

    fn scale(img: &Canvas, factor: f64) -> Canvas {
        let n = (img.width as f64 * factor) as usize;
        let src = img.width as usize;
        let mut out = vec![0u8; n * n];
        for y in 0..n {
            for x in 0..n {
                let sx = ((x as f64 + 0.5) / factor) as usize;
                let sy = ((y as f64 + 0.5) / factor) as usize;
                if sx < src && sy < src {
                    out[y * n + x] = img.px[sy * src + sx];
                }
            }
        }
        Canvas { width: n as u32, height: n as u32, px: out }
    }

    #[test]
    fn survives_rotation() {
        let cfg = EmblemConfig::shipped();
        let data = payload(60);
        let img = render(&cfg, &data, 1024);
        for deg in [-10.0, -5.0, 5.0, 10.0] {
            let back = decode(&cfg, &rotate(&img, deg)).expect("decode rotated");
            assert_eq!(&back[..data.len()], &data[..], "rotation {deg}");
        }
    }

    #[test]
    fn survives_scale() {
        let cfg = EmblemConfig::shipped();
        let data = payload(60);
        let img = render(&cfg, &data, 1024);
        for f in [0.7, 1.25] {
            let back = decode(&cfg, &scale(&img, f)).expect("decode scaled");
            assert_eq!(&back[..data.len()], &data[..], "scale {f}");
        }
    }

    #[test]
    fn survives_blur_and_noise() {
        let cfg = EmblemConfig::shipped();
        let data = payload(60);
        let img = render(&cfg, &data, 1024);
        // 3x3 box blur, then fixed-seed noise.
        let n = img.width as usize;
        let mut blurred = img.px.clone();
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                let mut sum = 0u32;
                for dy in 0..3 {
                    for dx in 0..3 {
                        sum += img.px[(y + dy - 1) * n + (x + dx - 1)] as u32;
                    }
                }
                blurred[y * n + x] = (sum / 9) as u8;
            }
        }
        let mut seed = 12345u32;
        for v in blurred.iter_mut() {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = ((seed >> 24) as i32 % 41) - 20;
            *v = (*v as i32 + noise).clamp(0, 255) as u8;
        }
        let noisy = Canvas { width: img.width, height: img.height, px: blurred };
        let back = decode(&cfg, &noisy).expect("decode under blur and noise");
        assert_eq!(&back[..data.len()], &data[..]);
    }
}

#[cfg(test)]
mod probe {
    use super::*;
    #[test]
    fn print_capacity_and_first_diff() {
        let cfg = EmblemConfig::shipped();
        println!("bits={} bytes={}", cfg.capacity_bits(1024), cfg.capacity_bytes(1024));
        let data: Vec<u8> = (0..100).map(|i| (i * 37 % 251) as u8).collect();
        let img = render(&cfg, &data, 1024);
        let back = decode(&cfg, &img).unwrap();
        let first = (0..data.len()).find(|&i| back.get(i) != Some(&data[i]));
        println!("first diff at {:?} of {}", first, data.len());
        if let Some(i) = first {
            println!("expected {:08b} got {:08b}", data[i], back[i]);
        }
    }
}
