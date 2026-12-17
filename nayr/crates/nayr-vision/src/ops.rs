//! Core image analysis: thresholding, connected components, frame quad
//! detection and perspective rectification.
//!
//! The detection logic is NAYR's own: it looks for the solid border ring that
//! every NVGF frame draws, fits the four sides of the largest dark region, and
//! rectifies the quad to the canonical cell grid. No third-party vision library
//! is involved (spec §6.6).

use nayr_core::{err, ErrorCode, NayrError, NayrResult};
use nayr_geometry::Homography;
use nayr_render::Canvas;

/// Otsu's method: the threshold that maximises between-class variance.
pub fn otsu_threshold(c: &Canvas) -> u8 {
    let mut hist = [0u64; 256];
    for &p in &c.px {
        hist[p as usize] += 1;
    }
    let total = c.px.len() as f64;
    if total == 0.0 {
        return 128;
    }
    let sum: f64 = (0..256).map(|i| i as f64 * hist[i] as f64).sum();
    let mut sum_b = 0.0;
    let mut w_b = 0.0;
    let mut best = -1.0;
    let mut best_t = 128u8;
    for t in 0..256 {
        w_b += hist[t] as f64;
        if w_b == 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f <= 0.0 {
            break;
        }
        sum_b += t as f64 * hist[t] as f64;
        let m_b = sum_b / w_b;
        let m_f = (sum - sum_b) / w_f;
        let between = w_b * w_f * (m_b - m_f) * (m_b - m_f);
        if between > best {
            best = between;
            best_t = t as u8;
        }
    }
    best_t
}

#[derive(Debug, Clone)]
pub struct Component {
    pub label: u32,
    pub area: usize,
    pub min_x: u32,
    pub min_y: u32,
    pub max_x: u32,
    pub max_y: u32,
}

/// 4-connected component labelling of the dark pixels.
pub fn label_dark_components(dark: &[bool], w: u32, h: u32) -> (Vec<u32>, Vec<Component>) {
    let mut labels = vec![0u32; dark.len()];
    let mut comps: Vec<Component> = Vec::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut next_label = 1u32;
    for start in 0..dark.len() {
        if !dark[start] || labels[start] != 0 {
            continue;
        }
        let label = next_label;
        next_label += 1;
        let mut comp = Component { label, area: 0, min_x: u32::MAX, min_y: u32::MAX, max_x: 0, max_y: 0 };
        stack.push(start);
        labels[start] = label;
        while let Some(idx) = stack.pop() {
            let x = (idx as u32) % w;
            let y = (idx as u32) / w;
            comp.area += 1;
            comp.min_x = comp.min_x.min(x);
            comp.min_y = comp.min_y.min(y);
            comp.max_x = comp.max_x.max(x);
            comp.max_y = comp.max_y.max(y);
            if x > 0 {
                let n = idx - 1;
                if dark[n] && labels[n] == 0 {
                    labels[n] = label;
                    stack.push(n);
                }
            }
            if x + 1 < w {
                let n = idx + 1;
                if dark[n] && labels[n] == 0 {
                    labels[n] = label;
                    stack.push(n);
                }
            }
            if y > 0 {
                let n = idx - w as usize;
                if dark[n] && labels[n] == 0 {
                    labels[n] = label;
                    stack.push(n);
                }
            }
            if y + 1 < h {
                let n = idx + w as usize;
                if dark[n] && labels[n] == 0 {
                    labels[n] = label;
                    stack.push(n);
                }
            }
        }
        comps.push(comp);
    }
    (labels, comps)
}

pub type Quad = [(f64, f64); 4];

#[derive(Debug, Clone)]
pub struct Detection {
    pub quad: Quad,
    pub confidence: f64,
    pub area_ratio: f64,
    pub border_darkness: f64,
    pub threshold: u8,
}

fn order_quad(mut pts: Vec<(f64, f64)>) -> Quad {
    let n = pts.len() as f64;
    let cx = pts.iter().map(|p| p.0).sum::<f64>() / n;
    let cy = pts.iter().map(|p| p.1).sum::<f64>() / n;
    pts.sort_by(|a, b| {
        let aa = (a.1 - cy).atan2(a.0 - cx);
        let ab = (b.1 - cy).atan2(b.0 - cx);
        aa.partial_cmp(&ab).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut area2 = 0.0;
    for i in 0..4 {
        let a = pts[i];
        let b = pts[(i + 1) % 4];
        area2 += a.0 * b.1 - b.0 * a.1;
    }
    if area2 < 0.0 {
        pts.reverse();
    }
    let start = (0..4)
        .min_by(|&i, &j| {
            let si = pts[i].0 + pts[i].1;
            let sj = pts[j].0 + pts[j].1;
            si.partial_cmp(&sj).unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(0);
    let mut out = [(0.0, 0.0); 4];
    for i in 0..4 {
        out[i] = pts[(start + i) % 4];
    }
    out
}

fn fit_line(points: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
    if points.len() < 8 {
        return None;
    }
    let n = points.len() as f64;
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let mut sxx = 0.0;
    let mut syy = 0.0;
    let mut sxy = 0.0;
    for p in points {
        let dx = p.0 - mx;
        let dy = p.1 - my;
        sxx += dx * dx;
        syy += dy * dy;
        sxy += dx * dy;
    }
    let theta = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    let (a, b) = (-theta.sin(), theta.cos());
    Some((a, b, -(a * mx + b * my)))
}

fn intersect(l1: (f64, f64, f64), l2: (f64, f64, f64)) -> Option<(f64, f64)> {
    let det = l1.0 * l2.1 - l2.0 * l1.1;
    if det.abs() < 1e-9 {
        return None;
    }
    let x = (l1.1 * l2.2 - l2.1 * l1.2) / det;
    let y = (l2.0 * l1.2 - l1.0 * l2.2) / det;
    Some((x, y))
}


/// Andrew's monotone chain convex hull.
pub fn convex_hull(mut pts: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    pts.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    pts.dedup();
    if pts.len() < 3 {
        return pts;
    }
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut lower: Vec<(f64, f64)> = Vec::new();
    for &p in &pts {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 0.0 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<(f64, f64)> = Vec::new();
    for &p in pts.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 0.0 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

fn point_segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let vx = b.0 - a.0;
    let vy = b.1 - a.1;
    let len2 = vx * vx + vy * vy;
    if len2 < 1e-12 {
        return ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt();
    }
    let t = (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / len2).clamp(0.0, 1.0);
    let px = a.0 + t * vx;
    let py = a.1 + t * vy;
    ((p.0 - px).powi(2) + (p.1 - py).powi(2)).sqrt()
}

fn distance_to_polygon(p: (f64, f64), poly: &[(f64, f64)]) -> f64 {
    let mut best = f64::INFINITY;
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let d = point_segment_distance(p, a, b);
        if d < best {
            best = d;
        }
    }
    best
}

/// Mean darkness (0..1) inside a pixel rectangle.
pub fn rect_darkness(c: &Canvas, x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let (x0, x1) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
    let (y0, y1) = if y0 <= y1 { (y0, y1) } else { (y1, y0) };
    let xs = x0.floor().max(0.0) as u32;
    let xe = x1.ceil().min(c.width as f64) as u32;
    let ys = y0.floor().max(0.0) as u32;
    let ye = y1.ceil().min(c.height as f64) as u32;
    let mut sum = 0.0;
    let mut n = 0usize;
    for y in ys..ye {
        for x in xs..xe {
            sum += (255 - c.get(x, y)) as f64 / 255.0;
            n += 1;
        }
    }
    if n == 0 {
        0.0
    } else {
        sum / n as f64
    }
}

/// Find the frame: the largest dark region is the border ring; fit its four
/// sides and intersect them into corners.
pub fn detect_frame(c: &Canvas) -> NayrResult<Detection> {
    if c.width < 32 || c.height < 32 {
        return err(ErrorCode::ImageTooSmall, "image below 32 px cannot hold a frame");
    }
    let threshold = otsu_threshold(c);
    let dark: Vec<bool> = c.px.iter().map(|&p| p <= threshold).collect();
    let (labels, comps) = label_dark_components(&dark, c.width, c.height);
    let biggest = comps
        .iter()
        .max_by_key(|k| k.area)
        .ok_or_else(|| NayrError::new(ErrorCode::FrameNotFound, "no dark region found"))?;
    let image_area = (c.width as f64) * (c.height as f64);
    if (biggest.area as f64) < image_area * 0.02 {
        return err(ErrorCode::FrameNotFound, "no dark region large enough to be a NAYR frame");
    }

    let mut boundary: Vec<(f64, f64)> = Vec::new();
    let w = c.width as i64;
    let h = c.height as i64;
    for y in biggest.min_y..=biggest.max_y {
        for x in biggest.min_x..=biggest.max_x {
            let idx = (y as usize) * c.width as usize + x as usize;
            if labels[idx] != biggest.label {
                continue;
            }
            let mut edge = false;
            for (dx, dy) in [(-1i64, 0i64), (1, 0), (0, -1), (0, 1)] {
                let nx = x as i64 + dx;
                let ny = y as i64 + dy;
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    edge = true;
                    break;
                }
                let nidx = (ny as usize) * c.width as usize + nx as usize;
                if labels[nidx] != biggest.label {
                    edge = true;
                    break;
                }
            }
            if edge {
                boundary.push((x as f64 + 0.5, y as f64 + 0.5));
            }
        }
    }
    if boundary.len() < 32 {
        return err(ErrorCode::FrameNotFound, "frame boundary too small");
    }

    // Corners: take the convex hull of the boundary and reduce it to four
    // vertices. The hull is exactly the outer rectangle for a clean frame, and
    // for a noisy one the four extreme vertices still are the corners. Using
    // min/max of x+y and x-y instead is ambiguous at exactly 45 degrees, where
    // two corners tie.
    let hull = convex_hull(boundary.clone());
    if hull.len() < 4 {
        return err(ErrorCode::FrameNotFound, "frame outline does not form a quadrilateral");
    }
    let mut corners: Vec<(f64, f64)> = if hull.len() == 4 {
        hull.clone()
    } else {
        let cx = hull.iter().map(|p| p.0).sum::<f64>() / hull.len() as f64;
        let cy = hull.iter().map(|p| p.1).sum::<f64>() / hull.len() as f64;
        let far = |from: (f64, f64)| {
            hull.iter()
                .copied()
                .max_by(|a, b| {
                    let da = (a.0 - from.0).powi(2) + (a.1 - from.1).powi(2);
                    let db = (b.0 - from.0).powi(2) + (b.1 - from.1).powi(2);
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                })
                .unwrap()
        };
        let p0 = far((cx, cy));
        let p2 = far(p0);
        let vx = p2.0 - p0.0;
        let vy = p2.1 - p0.1;
        let len = (vx * vx + vy * vy).sqrt().max(1e-9);
        let mut best_pos: Option<(f64, (f64, f64))> = None;
        let mut best_neg: Option<(f64, (f64, f64))> = None;
        for &p in &hull {
            let d = ((p.0 - p0.0) * vy - (p.1 - p0.1) * vx) / len;
            if d >= 0.0 {
                if best_pos.map(|(b, _)| d > b).unwrap_or(true) {
                    best_pos = Some((d, p));
                }
            } else if best_neg.map(|(b, _)| -d > b).unwrap_or(true) {
                best_neg = Some((-d, p));
            }
        }
        match (best_pos, best_neg) {
            (Some((_, a)), Some((_, b))) => vec![p0, a, p2, b],
            _ => return err(ErrorCode::FrameNotFound, "could not isolate four frame corners"),
        }
    };
    corners = order_quad(corners).to_vec();

    // Refine each side with a least-squares line through the *outer* boundary
    // points, then intersect neighbouring lines. Only points on the hull side of
    // the ring are used, otherwise the inner edge of the border would pull the
    // quad half a cell inwards.
    let outer: Vec<(f64, f64)> = boundary
        .iter()
        .copied()
        .filter(|&p| distance_to_polygon(p, &hull) <= 1.5)
        .collect();
    let mut sides: [Vec<(f64, f64)>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for &p in &outer {
        let mut best = 0usize;
        let mut best_d = f64::INFINITY;
        for s in 0..4 {
            let d = point_segment_distance(p, corners[s], corners[(s + 1) % 4]);
            if d < best_d {
                best_d = d;
                best = s;
            }
        }
        sides[best].push(p);
    }
    let mut lines: [Option<(f64, f64, f64)>; 4] = [None; 4];
    for s in 0..4 {
        lines[s] = fit_line(&sides[s]);
    }
    let as_quad = |v: &[(f64, f64)]| -> Quad { [v[0], v[1], v[2], v[3]] };
    let quad: Quad = if lines.iter().all(|l| l.is_some()) {
        let mut fitted = [(0.0, 0.0); 4];
        let mut ok = true;
        for s in 0..4 {
            match intersect(lines[(s + 3) % 4].unwrap(), lines[s].unwrap()) {
                Some(p) => fitted[s] = p,
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            order_quad(fitted.to_vec())
        } else {
            as_quad(&corners)
        }
    } else {
        as_quad(&corners)
    };

    let mut area2 = 0.0;
    for i in 0..4 {
        let a = quad[i];
        let b = quad[(i + 1) % 4];
        area2 += a.0 * b.1 - b.0 * a.1;
    }
    let poly_area = area2.abs() / 2.0;
    if poly_area < image_area * 0.01 {
        return err(ErrorCode::FrameNotFound, "detected quad is too small");
    }
    let side = |i: usize| {
        let a = quad[i];
        let b = quad[(i + 1) % 4];
        ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
    };
    let s0 = side(0);
    let s1 = side(1);
    let ratio = if s1 > 0.0 { s0 / s1 } else { 0.0 };
    if !(0.55..=1.8).contains(&ratio) {
        return err(
            ErrorCode::FrameNotFound,
            format!("detected quad is not square enough (side ratio {:.2})", ratio),
        );
    }

    // The fitted quad is the *outer* edge of the ring, so sample a hair inside
    // it; sampling exactly on the edge would land half on the white margin.
    let cx = quad.iter().map(|p| p.0).sum::<f64>() / 4.0;
    let cy = quad.iter().map(|p| p.1).sum::<f64>() / 4.0;
    let mut dark_hits = 0;
    let mut samples = 0;
    for s in 0..4 {
        let a = quad[s];
        let b = quad[(s + 1) % 4];
        for k in 0..50 {
            let t = 0.05 + 0.9 * (k as f64 / 49.0);
            let px = a.0 + (b.0 - a.0) * t;
            let py = a.1 + (b.1 - a.1) * t;
            let x = (px + (cx - px) * 0.012).round().clamp(0.0, c.width as f64 - 1.0) as u32;
            let y = (py + (cy - py) * 0.012).round().clamp(0.0, c.height as f64 - 1.0) as u32;
            samples += 1;
            if (255 - c.get(x, y)) as f64 / 255.0 > 0.5 {
                dark_hits += 1;
            }
        }
    }
    let border_darkness = dark_hits as f64 / samples as f64;
    if border_darkness < 0.5 {
        return err(
            ErrorCode::FrameNotFound,
            format!("frame border is only {:.0}% dark", border_darkness * 100.0),
        );
    }
    Ok(Detection { quad, confidence: border_darkness, area_ratio: poly_area / image_area, border_darkness, threshold })
}

/// Rectify a detected quad into a canonical image of `out_w` x `out_h` pixels.
pub fn rectify(c: &Canvas, quad: &Quad, out_w: u32, out_h: u32) -> Canvas {
    let dst = [
        (0.0, 0.0),
        (out_w as f64, 0.0),
        (out_w as f64, out_h as f64),
        (0.0, out_h as f64),
    ];
    let h = match Homography::from_quads(&dst, quad) {
        Some(h) => h,
        None => return Canvas::new(out_w, out_h, 255),
    };
    let mut out = Canvas::new(out_w, out_h, 255);
    for y in 0..out_h {
        for x in 0..out_w {
            let (sx, sy) = h.apply(x as f64 + 0.5, y as f64 + 0.5);
            out.set(x, y, bilinear(c, sx - 0.5, sy - 0.5));
        }
    }
    out
}

/// Bilinear sample with clamping at the edges.
pub fn bilinear(c: &Canvas, x: f64, y: f64) -> u8 {
    let x = x.clamp(0.0, c.width as f64 - 1.0);
    let y = y.clamp(0.0, c.height as f64 - 1.0);
    let x0 = x.floor() as u32;
    let y0 = y.floor() as u32;
    let x1 = (x0 + 1).min(c.width - 1);
    let y1 = (y0 + 1).min(c.height - 1);
    let fx = x - x0 as f64;
    let fy = y - y0 as f64;
    let p00 = c.get(x0, y0) as f64;
    let p10 = c.get(x1, y0) as f64;
    let p01 = c.get(x0, y1) as f64;
    let p11 = c.get(x1, y1) as f64;
    let top = p00 * (1.0 - fx) + p10 * fx;
    let bot = p01 * (1.0 - fx) + p11 * fx;
    (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use nayr_geometry::{Layout, QUIET_CELLS};
    use nayr_profiles::NVGF_STATIC_1;
    use nayr_render::{render_static, RenderOptions};

    fn frame_bytes(len: usize) -> Vec<u8> {
        let mut out = nayr_wire::FrameHeader::new(nayr_wire::MessageType::Data, [1u8; 16], 1, 0, 1, 0, len as u32)
            .encode()
            .to_vec();
        out.extend_from_slice(&vec![0x33; len]);
        let crc = nayr_wire::crc32c(&out);
        out.extend_from_slice(&crc.to_be_bytes());
        out
    }

    #[test]
    fn otsu_separates_two_levels() {
        let mut c = Canvas::new(10, 10, 240);
        for y in 0..5 {
            for x in 0..10 {
                c.set(x, y, 10);
            }
        }
        let t = otsu_threshold(&c);
        assert!((10..240).contains(&t), "threshold {}", t);
    }

    #[test]
    fn detects_its_own_frame() {
        let p = NVGF_STATIC_1;
        let r = render_static(p, &frame_bytes(40), RenderOptions { target_width_px: 600 }).unwrap();
        let det = detect_frame(&r.canvas).unwrap();
        assert!(det.border_darkness > 0.9, "border darkness {}", det.border_darkness);
        let layout = Layout::new(p);
        let expect_side = (layout.width() as f64) * r.px_per_cell as f64;
        let got = ((det.quad[1].0 - det.quad[0].0).powi(2) + (det.quad[1].1 - det.quad[0].1).powi(2)).sqrt();
        assert!((got - expect_side).abs() < 2.0, "side {} vs {}", got, expect_side);
        let q = QUIET_CELLS as f64 * r.px_per_cell as f64;
        assert!((det.quad[0].0 - q).abs() < 2.0, "corner x {} vs {}", det.quad[0].0, q);
    }

    #[test]
    fn rectify_maps_border_to_the_edge() {
        let p = NVGF_STATIC_1;
        let r = render_static(p, &frame_bytes(40), RenderOptions { target_width_px: 600 }).unwrap();
        let det = detect_frame(&r.canvas).unwrap();
        let layout = Layout::new(p);
        let out = rectify(&r.canvas, &det.quad, layout.width() as u32 * 20, layout.height() as u32 * 20);
        assert_eq!(out.width, layout.width() as u32 * 20);
        assert!(rect_darkness(&out, 2.0, 2.0, 380.0, 10.0) > 0.7);
    }

    #[test]
    fn blank_image_has_no_frame() {
        let c = Canvas::new(300, 300, 255);
        assert_eq!(detect_frame(&c).unwrap_err().code, ErrorCode::FrameNotFound);
    }
}
