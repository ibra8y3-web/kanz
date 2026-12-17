//! Optical degradation models used by the optical test suite and the phase A
//! comparison. Every function is a real image operation on real pixels; nothing
//! here fabricates a decode result.

use nayr_render::Canvas;

fn xorshift(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Rotate about the centre by `degrees`, expanding the canvas so nothing is
/// clipped. Newly exposed area is filled with the given background.
pub fn rotate(c: &Canvas, degrees: f64, background: u8) -> Canvas {
    let rad = degrees.to_radians();
    let (sin, cos) = rad.sin_cos();
    let w = c.width as f64;
    let h = c.height as f64;
    let nw = (w * cos.abs() + h * sin.abs()).ceil() as u32;
    let nh = (w * sin.abs() + h * cos.abs()).ceil() as u32;
    let mut out = Canvas::new(nw, nh, background);
    let cx = w / 2.0;
    let cy = h / 2.0;
    let ncx = nw as f64 / 2.0;
    let ncy = nh as f64 / 2.0;
    for y in 0..nh {
        for x in 0..nw {
            let dx = x as f64 + 0.5 - ncx;
            let dy = y as f64 + 0.5 - ncy;
            let sx = cx + dx * cos + dy * sin;
            let sy = cy - dx * sin + dy * cos;
            if sx >= 0.0 && sy >= 0.0 && sx < w && sy < h {
                out.set(x, y, crate::ops::bilinear(c, sx - 0.5, sy - 0.5));
            }
        }
    }
    out
}

/// Scale by `factor` with bilinear interpolation.
pub fn scale(c: &Canvas, factor: f64) -> Canvas {
    let nw = ((c.width as f64 * factor).round() as u32).max(1);
    let nh = ((c.height as f64 * factor).round() as u32).max(1);
    let mut out = Canvas::new(nw, nh, 255);
    for y in 0..nh {
        for x in 0..nw {
            let sx = (x as f64 + 0.5) / factor - 0.5;
            let sy = (y as f64 + 0.5) / factor - 0.5;
            out.set(x, y, crate::ops::bilinear(c, sx, sy));
        }
    }
    out
}

/// Additive Gaussian noise (Box-Muller on a xorshift stream).
pub fn gaussian_noise(c: &Canvas, sigma: f64, seed: u64) -> Canvas {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut out = c.clone();
    for p in out.px.iter_mut() {
        let u1 = ((xorshift(&mut state) >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
        let u2 = ((xorshift(&mut state) >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
        let n = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
        *p = (*p as f64 + sigma * n).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// Box blur of the given radius (twice, approximating a Gaussian).
pub fn blur(c: &Canvas, radius: u32) -> Canvas {
    if radius == 0 {
        return c.clone();
    }
    let mut cur = c.clone();
    for _ in 0..2 {
        let mut next = Canvas::new(c.width, c.height, 255);
        let r = radius as i64;
        for y in 0..c.height {
            for x in 0..c.width {
                let mut sum = 0u32;
                let mut n = 0u32;
                for dy in -r..=r {
                    for dx in -r..=r {
                        let nx = x as i64 + dx;
                        let ny = y as i64 + dy;
                        if nx >= 0 && ny >= 0 && nx < c.width as i64 && ny < c.height as i64 {
                            sum += cur.get(nx as u32, ny as u32) as u32;
                            n += 1;
                        }
                    }
                }
                next.set(x, y, (sum / n) as u8);
            }
        }
        cur = next;
    }
    cur
}

/// Directional (motion) blur of the given length and angle.
pub fn motion_blur(c: &Canvas, length: u32, degrees: f64) -> Canvas {
    let rad = degrees.to_radians();
    let (sx, sy) = (rad.cos(), rad.sin());
    let mut out = Canvas::new(c.width, c.height, 255);
    let half = length as f64 / 2.0;
    for y in 0..c.height {
        for x in 0..c.width {
            let mut sum = 0.0;
            let mut n = 0.0;
            let mut t = -half;
            while t <= half {
                sum += crate::ops::bilinear(c, x as f64 + sx * t, y as f64 + sy * t) as f64;
                n += 1.0;
                t += 1.0;
            }
            out.set(x, y, (sum / n).round() as u8);
        }
    }
    out
}

/// Brightness/gamma change, as when a screen is dimmed or a camera
/// under-exposes: `out = 255 * (in/255)^gamma * gain`.
pub fn tone(c: &Canvas, gamma: f64, gain: f64, offset: f64) -> Canvas {
    let mut out = c.clone();
    for p in out.px.iter_mut() {
        let v = (*p as f64 / 255.0).powf(gamma) * gain * 255.0 + offset;
        *p = v.round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// Cover rectangles (fractional coordinates 0..1) with a flat value, as when
/// part of the frame is occluded or out of the camera's view.
pub fn occlude(c: &Canvas, rects: &[(f64, f64, f64, f64)], value: u8) -> Canvas {
    let mut out = c.clone();
    for &(x0, y0, x1, y1) in rects {
        out.fill_rect(
            x0 * c.width as f64,
            y0 * c.height as f64,
            x1 * c.width as f64,
            y1 * c.height as f64,
            value,
        );
    }
    out
}

/// Perspective warp: the four corners are moved inward by the given fractions
/// of the side length (0.05 = 5% keystone).
pub fn perspective(c: &Canvas, keystone: f64) -> Canvas {
    let w = c.width as f64;
    let h = c.height as f64;
    let dx = w * keystone;
    let dy = h * keystone;
    let src = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
    let dst = [(dx, dy), (w - dx * 0.4, dy * 0.5), (w, h), (0.0, h)];
    let hmg = match nayr_geometry::Homography::from_quads(&src, &dst) {
        Some(m) => m,
        None => return c.clone(),
    };
    let mut out = Canvas::new(c.width, c.height, 255);
    for y in 0..c.height {
        for x in 0..c.width {
            let (sx, sy) = hmg.apply(x as f64 + 0.5, y as f64 + 0.5);
            out.set(x, y, crate::ops::bilinear(c, sx - 0.5, sy - 0.5));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use nayr_render::Canvas;

    #[test]
    fn rotation_preserves_mean_brightness() {
        let mut c = Canvas::new(64, 64, 255);
        c.fill_rect(16.0, 16.0, 48.0, 48.0, 0.0 as u8);
        let r = rotate(&c, 30.0, 255);
        assert!(r.width > c.width);
        // Rotation preserves total ink; the canvas grows, so compare ink.
        let ink = |c: &Canvas| c.px.iter().map(|&p| (255 - p) as f64).sum::<f64>();
        let i0 = ink(&c);
        let i1 = ink(&r);
        assert!((i0 - i1).abs() / i0 < 0.05, "ink {} vs {}", i0, i1);
    }

    #[test]
    fn noise_and_tone_are_reproducible() {
        let c = Canvas::new(32, 32, 128);
        let a = gaussian_noise(&c, 10.0, 42);
        let b = gaussian_noise(&c, 10.0, 42);
        assert_eq!(a, b);
        let d = gaussian_noise(&c, 10.0, 43);
        assert_ne!(a, d);
        let t = tone(&c, 1.8, 0.6, 0.0);
        assert!(t.get(0, 0) < c.get(0, 0));
    }

    #[test]
    fn occlude_covers_the_requested_area() {
        let c = Canvas::new(100, 100, 255);
        let o = occlude(&c, &[(0.0, 0.0, 0.5, 0.5)], 0);
        assert_eq!(o.get(10, 10), 0);
        assert_eq!(o.get(60, 60), 255);
    }
}
