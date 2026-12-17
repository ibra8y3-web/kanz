//! NAYR-OPTICAL-1: the optical code.
//!
//! The mark is four independent curved paths around a solid centre anchor, with
//! two asymmetric reference marks on the outside ring. Data lives in the run
//! pattern along the paths: as the payload changes, each path breaks into
//! different segments, so its inked length and the direction of its gaps change
//! with the data. There are no corners, no finder squares and no square grid,
//! and nothing here shares a symbol with any other symbology.
//!
//! Geometry is defined once, in [`CodeConfig`], and used by both the renderer
//! and the detector so the two cannot drift apart.
//!
//! Plain black ink on white paper. No colour is required or used.

/// A grayscale image, 0 = black ink, 255 = white paper.
#[derive(Clone, Debug, PartialEq)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub px: Vec<u8>,
}

impl Canvas {
    pub fn white(size: u32) -> Self {
        Canvas {
            width: size,
            height: size,
            px: vec![255; (size * size) as usize],
        }
    }

    pub fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return 255;
        }
        self.px[y as usize * self.width as usize + x as usize]
    }
}

/// Everything about the mark that the renderer and the detector must agree on.
///
/// All radii are fractions of the image side.
#[derive(Clone, Debug)]
pub struct CodeConfig {
    /// Number of independent data paths.
    pub paths: usize,
    /// Angular positions along each path.
    pub positions: usize,
    /// Positions each symbol is held for. Two is the minimum that keeps a path
    /// smooth: a symbol can only change every second position, so the curve
    /// cannot reverse on every step.
    pub run: usize,
    /// The radial offsets a path can take at one position, in design units.
    /// Two bits pick one of these four, so each position carries two bits.
    pub levels: Vec<f64>,
    /// Radius of the innermost data path.
    pub path_r0: f64,
    /// Distance between neighbouring paths.
    pub path_pitch: f64,
    /// Radial thickness of a data path.
    pub path_thick: f64,
    /// Radius of the solid centre anchor.
    pub anchor_r: f64,
    /// The index mark: the thick reference, the one that fixes the angle.
    pub index_in: f64,
    pub index_out: f64,
    /// The counterweight: same angular width, deliberately thinner, so the two
    /// references can never be confused for each other.
    pub ref_in: f64,
    pub ref_out: f64,
    /// Angular width of the index mark, in degrees.
    pub mark_deg: f64,
    /// Angular width of the counterweight, in degrees. Deliberately narrower
    /// than the index mark, so the two references differ in both shape and
    /// thickness and cannot be swapped for one another.
    pub ref_deg: f64,
}

impl CodeConfig {
    /// The shipped code: four paths, 192 positions each in runs of three, two
    /// bits a symbol, 512 bits of raw bits and 60 bytes of payload.
    ///
    /// The paths sit far enough out that one position is a long piece of arc,
    /// and the four levels are close together, so a full-capacity code is still
    /// a set of gentle waves instead of a sawtooth.
    pub fn shipped() -> Self {
        CodeConfig {
            paths: 4,
            positions: 192,
            run: 3,
            levels: vec![-0.0080, -0.0027, 0.0027, 0.0080],
            path_r0: 0.235,
            path_pitch: 0.050,
            path_thick: 0.016,
            anchor_r: 0.042,
            index_in: 0.415,
            index_out: 0.480,
            ref_in: 0.415,
            ref_out: 0.445,
            mark_deg: 9.0,
            ref_deg: 3.5,
        }
    }

    /// One bit a symbol instead of two: same geometry, half the payload, and a
    /// smaller radial step. Kept so the trade-off is measured, not assumed.
    pub fn one_bit() -> Self {
        CodeConfig {
            levels: vec![-0.0080, 0.0080],
            ..CodeConfig::shipped()
        }
    }

    /// Two positions a symbol instead of three: a quarter more payload and a
    /// visibly busier curve. Kept for the same reason.
    pub fn dense() -> Self {
        CodeConfig {
            positions: 160,
            run: 2,
            ..CodeConfig::shipped()
        }
    }

    /// Bits each angular position carries.
    pub fn bits_per_pos(&self) -> usize {
        match self.levels.len() {
            2 => 1,
            4 => 2,
            n => panic!("a code needs 2 or 4 levels, not {n}"),
        }
    }

    /// Radius of data path `i`.
    pub fn radius(&self, i: usize) -> f64 {
        self.path_r0 + i as f64 * self.path_pitch
    }

    /// Outer radius of the whole mark, which is the far edge of the index mark.
    pub fn outer_r(&self) -> f64 {
        self.index_out
    }

    /// Symbols along one path.
    pub fn symbols(&self) -> usize {
        self.positions / self.run
    }

    /// Total raw bits in one code.
    pub fn bits(&self) -> usize {
        self.paths * self.symbols() * self.bits_per_pos()
    }

    /// Bits spent on framing: version, payload length, CRC-16.
    pub fn header_bits(&self) -> usize {
        4 + 11 + 16
    }

    /// Largest payload one code can carry, in whole bytes.
    pub fn capacity_bytes(&self) -> usize {
        (self.bits() - self.header_bits()) / 8
    }

    fn slot_deg(&self) -> f64 {
        360.0 / self.positions as f64
    }
}

// ---------------------------------------------------------------------------
// framing
// ---------------------------------------------------------------------------

fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn push_bits(out: &mut Vec<bool>, value: u32, count: usize) {
    for k in (0..count).rev() {
        out.push((value >> k) & 1 == 1);
    }
}

fn take_bits(bits: &[bool], at: &mut usize, count: usize) -> u32 {
    let mut v = 0u32;
    for _ in 0..count {
        v = (v << 1) | bits[*at] as u32;
        *at += 1;
    }
    v
}

/// Frame a payload into the bit stream the mark carries.
pub fn encode(cfg: &CodeConfig, payload: &[u8]) -> Result<Vec<bool>, String> {
    if payload.len() > cfg.capacity_bytes() {
        return Err(format!(
            "payload is {} bytes, one code carries {}",
            payload.len(),
            cfg.capacity_bytes()
        ));
    }
    let mut bits = Vec::with_capacity(cfg.bits());
    push_bits(&mut bits, VERSION, 4);
    push_bits(&mut bits, payload.len() as u32, 11);
    push_bits(&mut bits, crc16(payload) as u32, 16);
    for &b in payload {
        push_bits(&mut bits, b as u32, 8);
    }
    // Fill the unused positions with a deterministic scramble of the payload,
    // seeded by its own CRC. Nothing is read back from here (the length says
    // where the payload ends), but it keeps a short code from looking like three
    // blank rings: every code is equally rich, and the filler changes with the
    // data.
    let mut state = (crc16(payload) as u64) << 16 | payload.len() as u64 | 1;
    while bits.len() < cfg.bits() {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        bits.push(state & 1 == 1);
    }
    Ok(bits)
}

/// The version this build reads and writes.
pub const VERSION: u32 = 1;

fn unframe(cfg: &CodeConfig, bits: &[bool]) -> Result<Vec<u8>, String> {
    if bits.len() < cfg.header_bits() {
        return Err("bit stream is shorter than the header".into());
    }
    let mut at = 0usize;
    let version = take_bits(bits, &mut at, 4);
    if version != VERSION {
        return Err(format!("unsupported code version {version}"));
    }
    let len = take_bits(bits, &mut at, 11) as usize;
    let crc = take_bits(bits, &mut at, 16) as u16;
    if len > cfg.capacity_bytes() {
        return Err(format!("declared length {len} exceeds capacity"));
    }
    if cfg.header_bits() + len * 8 > bits.len() {
        return Err("declared length runs past the end of the code".into());
    }
    let mut payload = Vec::with_capacity(len);
    for _ in 0..len {
        payload.push(take_bits(bits, &mut at, 8) as u8);
    }
    let got = crc16(&payload);
    if got != crc {
        return Err(format!("CRC mismatch: header {crc:04X}, payload {got:04X}"));
    }
    Ok(payload)
}

// ---------------------------------------------------------------------------
// rendering
// ---------------------------------------------------------------------------

fn ang_dist_deg(a: f64, b: f64) -> f64 {
    let mut d = (a - b).abs() % 360.0;
    if d > 180.0 {
        d = 360.0 - d;
    }
    d
}

fn level_of(bits: &[bool], cfg: &CodeConfig, i: usize, pos: isize) -> usize {
    let n = cfg.symbols() as isize;
    let p = pos.rem_euclid(n) as usize;
    let bpp = cfg.bits_per_pos();
    let k = (i * cfg.symbols() + p) * bpp;
    let mut v = 0usize;
    for b in 0..bpp {
        v = (v << 1) | bits[k + b] as usize;
    }
    v
}

/// Where path `i` sits at angle `th`. The four level choices are joined by a
/// Catmull-Rom spline, so each path is one smooth curve that flows with the
/// data instead of a comb of steps. The spline passes exactly through the level
/// chosen at every position, which is what the detector reads.
fn path_target(cfg: &CodeConfig, bits: &[bool], i: usize, th: f64) -> f64 {
    let posf = th / (cfg.slot_deg() * cfg.run as f64);
    let base = posf.floor();
    let u = posf - base;
    let j = base as isize;
    let lv = |p: isize| cfg.levels[level_of(bits, cfg, i, p)];
    let (p0, p1, p2, p3) = (lv(j - 1), lv(j), lv(j + 1), lv(j + 2));
    let v = 0.5 * ((2.0 * p1)
        + (-p0 + p2) * u
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * u * u
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * u * u * u);
    cfg.radius(i) + v
}

/// Draw the mark. `bits` comes from [`encode`].
pub fn render(cfg: &CodeConfig, bits: &[bool], size: u32) -> Canvas {
    let s = size as f64;
    let mut canvas = Canvas::white(size);
    let c = s / 2.0;
    // 2x2 supersampling: flat, clean edges at every size.
    let offsets = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
    for y in 0..size {
        for x in 0..size {
            let mut hits = 0u32;
            for (ox, oy) in offsets {
                let dx = x as f64 + ox - c;
                let dy = y as f64 + oy - c;
                let r = (dx * dx + dy * dy).sqrt() / s;
                if r > cfg.outer_r() + 0.01 {
                    continue;
                }
                let mut th = dy.atan2(dx).to_degrees();
                if th < 0.0 {
                    th += 360.0;
                }
                if r <= cfg.anchor_r {
                    hits += 1;
                    continue;
                }
                // reference marks
                if r >= cfg.index_in && r <= cfg.index_out && ang_dist_deg(th, 0.0) <= cfg.mark_deg / 2.0 {
                    hits += 1;
                    continue;
                }
                if r >= cfg.ref_in && r <= cfg.ref_out && ang_dist_deg(th, 180.0) <= cfg.ref_deg / 2.0 {
                    hits += 1;
                    continue;
                }
                // data paths: a continuous curve whose radius at each angular
                // position is the level the data chose for it
                for i in 0..cfg.paths {
                    let target = path_target(cfg, bits, i, th);
                    if (r - target).abs() <= cfg.path_thick / 2.0 {
                        hits += 1;
                        break;
                    }
                }
            }
            if hits > 0 {
                let v = 255 - (hits as u32 * 255 / 4) as u8;
                canvas.px[y as usize * size as usize + x as usize] = v;
            }
        }
    }
    canvas
}

// ---------------------------------------------------------------------------
// detection
// ---------------------------------------------------------------------------

/// Otsu threshold over the whole image.
fn otsu(img: &Canvas) -> u8 {
    let mut hist = [0u32; 256];
    for &p in &img.px {
        hist[p as usize] += 1;
    }
    let total: u32 = img.px.len() as u32;
    let sum: u64 = (0..256).map(|i| i as u64 * hist[i] as u64).sum();
    let mut sum_b = 0u64;
    let mut w_b = 0u32;
    let mut best = (0.0, 128u8);
    for t in 0..256 {
        w_b += hist[t];
        if w_b == 0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0 {
            break;
        }
        sum_b += t as u64 * hist[t] as u64;
        let m_b = sum_b as f64 / w_b as f64;
        let m_f = (sum - sum_b) as f64 / w_f as f64;
        let between = w_b as f64 * w_f as f64 * (m_b - m_f) * (m_b - m_f);
        if between > best.0 {
            best = (between, t as u8);
        }
    }
    best.1
}

fn ink_mask(img: &Canvas) -> Vec<bool> {
    let t = otsu(img);
    // Ink is the dark side. With a clean two-tone image Otsu lands between the
    // two peaks; the extra 8 keeps anti-aliased edges on the paper side.
    img.px.iter().map(|&p| p < t).collect()
}

/// Where the detector found the mark.
#[derive(Clone, Copy, Debug)]
pub struct Located {
    pub cx: f64,
    pub cy: f64,
    /// Pixels per unit of the design space.
    pub scale: f64,
    /// Angle of the index mark, in degrees.
    pub rot: f64,
}

/// Read the mark back. Returns the payload only when the CRC agrees.
pub fn decode(cfg: &CodeConfig, img: &Canvas) -> Result<Vec<u8>, String> {
    let loc = locate(cfg, img)?;
    let bits = sample(cfg, img, &loc)?;
    unframe(cfg, &bits)
}

/// Find the centre, scale and rotation of the mark.
///
/// The centre comes from the solid anchor, which is the only ink in the middle
/// of the design and is symmetric, so its centroid is the true centre. The
/// scale comes from the far edge of the index mark, which is a designed
/// distance, not a measured statistic. The angle comes from the same mark,
/// picked out of the outer ring by its radial thickness.
pub fn locate(cfg: &CodeConfig, img: &Canvas) -> Result<Located, String> {
    let mask = ink_mask(img);
    let w = img.width as i64;
    let h = img.height as i64;
    if mask.iter().filter(|&&m| m).count() < 64 {
        return Err("no code found: the image has almost no ink".into());
    }
    let (cx, cy) = anchor_centre(&mask, img.width, img.height)
        .ok_or_else(|| "no centre anchor found: this is not a NAYR optical code".to_string())?;

    // Rough scale from the farthest ink, enough to place the reference scan.
    let mut far = 0f64;
    for y in 0..h {
        for x in 0..w {
            if mask[(y * w + x) as usize] {
                let dx = x as f64 + 0.5 - cx;
                let dy = y as f64 + 0.5 - cy;
                far = far.max((dx * dx + dy * dy).sqrt());
            }
        }
    }
    if far < 40.0 {
        return Err(format!("mark is too small to read: {far:.0} px radius"));
    }
    let s0 = far / cfg.outer_r();

    // Sweep the outer ring: the index mark is the reference that reaches
    // furthest out and is thicker than the counterweight on the far side.
    let step = 0.25f64;
    let n_bins = (360.0 / step) as usize;
    let inner = (cfg.index_in - 0.02) * s0;
    let outer = (cfg.index_out + 0.02) * s0;
    let gate = 0.05 * s0;
    let mut sum_sin = 0f64;
    let mut sum_cos = 0f64;
    let mut found = 0usize;
    let mut reach = Vec::with_capacity(n_bins);
    for b in 0..n_bins {
        let th = (b as f64 * step).to_radians();
        let (sin, cos) = th.sin_cos();
        let mut first = None;
        let mut last = 0f64;
        let mut t = inner;
        while t <= outer {
            let xi = (cx + cos * t) as i64;
            let yi = (cy + sin * t) as i64;
            let hit = xi >= 0 && yi >= 0 && xi < w && yi < h && mask[(yi * w + xi) as usize];
            if hit {
                if first.is_none() {
                    first = Some(t);
                }
                last = t;
            }
            t += 0.5;
        }
        reach.push(last);
        if let Some(f) = first {
            if last - f > gate {
                sum_sin += sin;
                sum_cos += cos;
                found += 1;
            }
        }
    }
    if found == 0 {
        return Err("no index mark found: the code is not present or not black on white".into());
    }
    let mut rot = sum_sin.atan2(sum_cos).to_degrees();
    if rot < 0.0 {
        rot += 360.0;
    }
    // Scale from the index mark's own far edge, sampled only where it lives.
    let mut index_reach = 0f64;
    for b in 0..n_bins {
        let th = b as f64 * step;
        if ang_dist_deg(th, rot) <= 6.0 {
            index_reach = index_reach.max(reach[b]);
        }
    }
    if index_reach <= 0.0 {
        return Err("index mark has no measurable extent".into());
    }
    let scale = index_reach / cfg.index_out;
    if scale < 40.0 {
        return Err(format!("mark is too small to read: {scale:.0} px radius"));
    }
    Ok(Located { cx, cy, scale, rot })
}

/// Centroid of the ink blob nearest the middle of the image: the anchor.
fn anchor_centre(mask: &[bool], width: u32, height: u32) -> Option<(f64, f64)> {
    let w = width as i64;
    let h = height as i64;
    let cx0 = width as f64 / 2.0;
    let cy0 = height as f64 / 2.0;
    let mut best = None::<(f64, i64, i64)>;
    for y in 0..h {
        for x in 0..w {
            if mask[(y * w + x) as usize] {
                let dx = x as f64 + 0.5 - cx0;
                let dy = y as f64 + 0.5 - cy0;
                let d = dx * dx + dy * dy;
                if best.map(|b| d < b.0).unwrap_or(true) {
                    best = Some((d, x, y));
                }
            }
        }
    }
    let (_, sx, sy) = best?;
    // flood fill that blob
    let mut seen = vec![false; mask.len()];
    let mut stack = vec![(sx, sy)];
    seen[(sy * w + sx) as usize] = true;
    let (mut ax, mut ay, mut n) = (0f64, 0f64, 0u64);
    while let Some((x, y)) = stack.pop() {
        ax += x as f64 + 0.5;
        ay += y as f64 + 0.5;
        n += 1;
        for (dx, dy) in [(1i64, 0i64), (-1, 0), (0, 1), (0, -1)] {
            let nx = x + dx;
            let ny = y + dy;
            if nx < 0 || ny < 0 || nx >= w || ny >= h {
                continue;
            }
            let k = (ny * w + nx) as usize;
            if mask[k] && !seen[k] {
                seen[k] = true;
                stack.push((nx, ny));
            }
        }
    }
    if n < 16 {
        return None;
    }
    Some((ax / n as f64, ay / n as f64))
}

/// Read the two bits each position carries, given where the mark is.
///
/// Each position is read by measuring where the path's ink actually sits in the
/// radial window, then taking the nearest of the four designed levels. Nothing
/// is guessed: a position with no ink in its window is an error, not a zero.
pub fn sample(cfg: &CodeConfig, img: &Canvas, loc: &Located) -> Result<Vec<bool>, String> {
    let mask = ink_mask(img);
    let w = img.width as i64;
    let h = img.height as i64;
    let (cx, cy, scale, rot) = (loc.cx, loc.cy, loc.scale, loc.rot);
    let slot = cfg.slot_deg();
    let window = 0.020 * scale;
    let mut bits = vec![false; cfg.bits()];
    for i in 0..cfg.paths {
        let pr = cfg.radius(i) * scale;
        for j in 0..cfg.symbols() {
            // Read at the start of the run, where the spline passes exactly
            // through the chosen level.
            let mid = rot + j as f64 * cfg.run as f64 * slot;
            let mut sum = 0f64;
            let mut n = 0u32;
            for da in [-0.08, -0.04, 0.0, 0.04, 0.08] {
                let th = (mid + da * slot).to_radians();
                let (sin, cos) = th.sin_cos();
                let mut t = -window;
                while t <= window {
                    let r = pr + t;
                    let xi = (cx + cos * r) as i64;
                    let yi = (cy + sin * r) as i64;
                    if xi >= 0 && yi >= 0 && xi < w && yi < h && mask[(yi * w + xi) as usize] {
                        sum += r;
                        n += 1;
                    }
                    t += 0.5;
                }
            }
            if n < 8 {
                return Err(format!(
                    "path {i} position {j} has no ink: the code is damaged or the mark is not present"
                ));
            }
            let offset = (sum / n as f64 - pr) / scale;
            let mut best = 0usize;
            let mut best_d = f64::INFINITY;
            for (k, &lv) in cfg.levels.iter().enumerate() {
                let d = (offset - lv).abs();
                if d < best_d {
                    best_d = d;
                    best = k;
                }
            }
            let bpp = cfg.bits_per_pos();
            let k = (i * cfg.symbols() + j) * bpp;
            for b in 0..bpp {
                bits[k + b] = (best >> (bpp - 1 - b)) & 1 == 1;
            }
        }
    }
    Ok(bits)
}

// ---------------------------------------------------------------------------
// helpers used by tests and examples
// ---------------------------------------------------------------------------

/// Rotate an image about its centre, filling with paper.
pub fn rotate(img: &Canvas, deg: f64) -> Canvas {
    let s = img.width as f64;
    let c = s / 2.0;
    let (sin, cos) = (-deg).to_radians().sin_cos();
    let mut out = Canvas::white(img.width);
    for y in 0..img.height {
        for x in 0..img.width {
            let dx = x as f64 + 0.5 - c;
            let dy = y as f64 + 0.5 - c;
            let sx = c + dx * cos - dy * sin;
            let sy = c + dx * sin + dy * cos;
            // bilinear
            let x0 = sx.floor() as i32;
            let y0 = sy.floor() as i32;
            let fx = sx - x0 as f64;
            let fy = sy - y0 as f64;
            let p = |xx: i32, yy: i32| img.at(xx, yy) as f64;
            let v = p(x0, y0) * (1.0 - fx) * (1.0 - fy)
                + p(x0 + 1, y0) * fx * (1.0 - fy)
                + p(x0, y0 + 1) * (1.0 - fx) * fy
                + p(x0 + 1, y0 + 1) * fx * fy;
            out.px[y as usize * img.width as usize + x as usize] = v.round().clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// 3x3 box blur.
pub fn blur(img: &Canvas) -> Canvas {
    let mut out = img.clone();
    for y in 0..img.height as i32 {
        for x in 0..img.width as i32 {
            let mut sum = 0u32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    sum += img.at(x + dx, y + dy) as u32;
                }
            }
            out.px[(y as u32 * img.width + x as u32) as usize] = (sum / 9) as u8;
        }
    }
    out
}

/// Add deterministic gaussian-ish noise with the given standard deviation.
pub fn noise(img: &Canvas, sigma: f64, seed: u64) -> Canvas {
    let mut out = img.clone();
    let mut state = seed | 1;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state as f64 / u64::MAX as f64) - 0.5
    };
    for p in out.px.iter_mut() {
        let n = next() * sigma * 3.4641; // uniform sum-ish, unit-ish variance
        *p = (*p as f64 + n).round().clamp(0.0, 255.0) as u8;
    }
    out
}

/// Darken the ink toward grey, to test threshold headroom.
pub fn tone(img: &Canvas, ink: u8) -> Canvas {
    let mut out = img.clone();
    for p in out.px.iter_mut() {
        *p = ink + (*p as u32 * (255 - ink as u32) / 255) as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 37 + 11) as u8).collect()
    }

    #[test]
    fn capacity_is_pinned() {
        let cfg = CodeConfig::shipped();
        assert_eq!(cfg.bits(), 512);
        assert_eq!(cfg.capacity_bytes(), 60);
        let dense = CodeConfig::dense();
        assert_eq!(dense.bits(), 640);
        assert_eq!(dense.capacity_bytes(), 76);
        let one = CodeConfig::one_bit();
        assert_eq!(one.bits(), 256);
        assert_eq!(one.capacity_bytes(), 28);
    }

    #[test]
    fn roundtrip_at_shipping_sizes() {
        let cfg = CodeConfig::shipped();
        let data = payload(60);
        let bits = encode(&cfg, &data).unwrap();
        for size in [1024u32, 1536, 2048] {
            let img = render(&cfg, &bits, size);
            let got = decode(&cfg, &img).expect("decode");
            assert_eq!(got, data, "size {size}");
        }
    }

    #[test]
    fn both_level_counts_roundtrip() {
        for cfg in [CodeConfig::shipped(), CodeConfig::one_bit(), CodeConfig::dense()] {
            let data = payload(cfg.capacity_bytes());
            let bits = encode(&cfg, &data).unwrap();
            let img = render(&cfg, &bits, 1024);
            assert_eq!(decode(&cfg, &img).unwrap(), data, "{:?} levels", cfg.levels.len());
        }
    }

    #[test]
    fn short_payloads_roundtrip() {
        let cfg = CodeConfig::shipped();
        for n in [0usize, 1, 7, 40, 60] {
            let data = payload(n);
            let bits = encode(&cfg, &data).unwrap();
            let img = render(&cfg, &bits, 1024);
            assert_eq!(decode(&cfg, &img).unwrap(), data, "length {n}");
        }
    }

    #[test]
    fn rejects_payload_over_capacity() {
        let cfg = CodeConfig::shipped();
        assert!(encode(&cfg, &payload(61)).is_err());
    }

    #[test]
    fn survives_rotation() {
        let cfg = CodeConfig::shipped();
        let data = payload(60);
        let bits = encode(&cfg, &data).unwrap();
        let img = render(&cfg, &bits, 1024);
        for deg in [-15.0f64, -10.0, -5.0, 5.0, 10.0, 15.0, 30.0, 90.0, 180.0] {
            let rot = rotate(&img, deg);
            let got = decode(&cfg, &rot).unwrap_or_else(|e| panic!("rotation {deg}: {e}"));
            assert_eq!(got, data, "rotation {deg}");
        }
    }

    #[test]
    fn survives_scale() {
        let cfg = CodeConfig::shipped();
        let data = payload(60);
        let bits = encode(&cfg, &data).unwrap();
        for size in [896u32, 1024, 1280] {
            let img = render(&cfg, &bits, size);
            assert_eq!(decode(&cfg, &img).unwrap(), data, "size {size}");
        }
    }

    #[test]
    fn survives_blur_and_noise() {
        let cfg = CodeConfig::shipped();
        let data = payload(60);
        let bits = encode(&cfg, &data).unwrap();
        let img = render(&cfg, &bits, 1024);
        assert_eq!(decode(&cfg, &blur(&img)).unwrap(), data, "blur");
        assert_eq!(decode(&cfg, &noise(&img, 20.0, 7)).unwrap(), data, "noise");
        let both = noise(&blur(&img), 12.0, 99);
        assert_eq!(decode(&cfg, &both).unwrap(), data, "blur + noise");
    }

    #[test]
    fn survives_grey_ink() {
        let cfg = CodeConfig::shipped();
        let data = payload(60);
        let bits = encode(&cfg, &data).unwrap();
        let img = tone(&render(&cfg, &bits, 1024), 60);
        assert_eq!(decode(&cfg, &img).unwrap(), data);
    }

    #[test]
    fn blank_image_is_reported_not_guessed() {
        let cfg = CodeConfig::shipped();
        let blank = Canvas::white(1024);
        let err = decode(&cfg, &blank).unwrap_err();
        assert!(err.contains("no code found") || err.contains("index"), "{err}");
    }

    #[test]
    fn corrupted_payload_fails_the_crc() {
        let cfg = CodeConfig::shipped();
        let data = payload(60);
        let mut bits = encode(&cfg, &data).unwrap();
        bits[100] = !bits[100];
        let img = render(&cfg, &bits, 1024);
        let err = decode(&cfg, &img).unwrap_err();
        assert!(err.contains("CRC"), "{err}");
    }
}
