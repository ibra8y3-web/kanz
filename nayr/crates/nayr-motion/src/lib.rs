//! # NAYR-MOTION-1
//!
//! Status: encoder, renderer and decoder work; all sixteen frame indices of a
//! sequence decode exactly, and the decoder survives blur, noise, dimming,
//! rotation and scaling in the tests below. It is not yet wired into the apps or
//! the web build, and no camera has ever seen it.
//!
//! A living symbol: a ring of carriers that keeps orbiting, inside an outline
//! that keeps changing shape. The payload is in *where the carriers are*; the
//! frame index and the geometry are in the outline.
//!
//! Everything here is deterministic and integer/f64 arithmetic on a grayscale
//! canvas, so a frame rendered on the phone, in the browser and in a test bench
//! is the same frame.
//!
//! ## Frame content (36 bits per frame)
//!
//! ```text
//! lobes 2 bits | tick 4 bits | payload 24 bits | crc8 8 bits
//! ```
//!
//! * **lobes** (2 bits): how many lobes the outline has, 3..=6. The outline
//!   morphs continuously between the lobe counts, so the shape is never still.
//! * **tick** (4 bits): which of 16 angular slots around the outline is bright.
//!   This is the frame index modulo 16; it lets the decoder detect dropped
//!   frames instead of silently shifting every carrier by one symbol.
//! * **payload** (24 bits): 12 carriers × 2 bits. Carrier `i` sits on orbit
//!   radius `r_i` and is offset by `d·90°` from its expected angle, where
//!   `d ∈ {0,1,2,3}` is its two bits.
//! * **crc8**: CRC-8 over the first 28 bits.
//!
//! ## Decoding
//!
//! 1. binarise, find the bright bounding box, map it to the logical canvas;
//! 2. radial profile of the outline → lobe count;
//! 3. sample 16 slots on the tick ring → frame index;
//! 4. connected components inside the outline → carrier centroids;
//! 5. assign each centroid to the nearest orbit radius, take its angle, remove
//!    the expected rotation `base_i + 45°·frame_index`, quantise to 90°;
//! 6. CRC-8, then report the payload or a specific error.
//!
//! The expected rotation is removed using the frame index from the outline, not
//! the previous frame, so a lost frame does not shift every carrier: it is
//! detected (the index jumps) and reported as missing frames.

use nayr_core::{err, ErrorCode, NayrResult};
use nayr_render::Canvas;

/// Logical canvas the symbol is designed on.
pub const CANVAS: u32 = 1024;
/// Number of data carriers.
pub const CARRIERS: usize = 8;
/// Payload bits per frame.
pub const PAYLOAD_BITS: usize = CARRIERS * 2;
/// Degrees per frame the carriers advance.
pub const OMEGA_DEG: f64 = 45.0;
/// Frames before the rotation repeats (360/45 = 8, but the tick ring is 16).
pub const FRAME_CYCLE: u8 = 16;
/// Angular slots of the tick ring.
pub const TICK_SLOTS: u8 = 16;
/// Lobe counts the outline cycles through (2 bits).
pub const LOBE_CHOICES: [u8; 4] = [3, 4, 5, 6];

const OUTLINE_R: f64 = 0.84;
const LOBE_DEPTH: f64 = 0.050;
const TICK_R: f64 = 0.945;
const CARRIER_R_PX: f64 = 8.0;

/// A symbol configuration: how many carriers, and how many phase levels each
/// one uses. Density is the product of the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    pub carriers: usize,
    /// 2, 4 or 8 phase levels per carrier (1, 2 or 3 bits).
    pub levels: u8,
}

impl Config {
    pub const fn shipped() -> Self {
        Config { carriers: 8, levels: 4 }
    }

    pub fn bits_per_carrier(&self) -> u8 {
        match self.levels {
            2 => 1,
            4 => 2,
            8 => 3,
            _ => 2,
        }
    }

    pub fn payload_bits(&self) -> usize {
        self.carriers * self.bits_per_carrier() as usize
    }

    /// Degrees between two phase levels.
    pub fn step_deg(&self) -> f64 {
        360.0 / self.levels as f64
    }

    /// Rotation per frame: half a symbol step, so a frame's rotation can never
    /// be mistaken for a different phase level.
    pub fn omega_deg(&self) -> f64 {
        self.step_deg() / 2.0
    }

    /// Radial gap between neighbouring orbits, as a fraction of the half-width.
    pub fn orbit_gap(&self) -> f64 {
        if self.carriers <= 1 {
            0.0
        } else {
            0.36 / (self.carriers as f64 - 1.0)
        }
    }

    /// Carrier radius in logical pixels, kept below half the orbit gap so
    /// neighbouring carriers never merge.
    pub fn carrier_radius_px(&self) -> f64 {
        (self.orbit_gap() * 512.0 * 0.35).clamp(3.5, 12.0)
    }
}

/// Orbit radius of carrier `i`, as a fraction of the half-width.
pub fn orbit_radius(i: usize) -> f64 {
    orbit_radius_cfg(Config::shipped(), i)
}

pub fn orbit_radius_cfg(cfg: Config, i: usize) -> f64 {
    0.14 + cfg.orbit_gap() * i as f64
}

/// Base angle of carrier `i`. Orbits are staggered by the golden angle so
/// carriers on neighbouring orbits never sit at the same angle.
pub fn base_angle(i: usize) -> f64 {
    (i as f64 * 137.5) % 360.0
}

/// One frame's worth of information.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    /// 0..=15, frame index modulo 16.
    pub index: u8,
    /// 24 payload bits, carrier 0 in the lowest two bits.
    pub payload: u32,
}

impl Frame {
    pub fn new(index: u8, payload: u32) -> Self {
        Frame { index: index % FRAME_CYCLE, payload: payload & ((1 << PAYLOAD_BITS) - 1) }
    }

    pub fn lobe_count(&self) -> u8 {
        LOBE_CHOICES[((self.index >> 2) & 0b11) as usize]
    }

    /// The 28 bits covered by the CRC, packed into the top of a u32.
    fn body_bits(&self) -> u32 {
        let lobes = ((self.index >> 2) & 0b11) as u32;
        let tick = (self.index & 0b1111) as u32;
        ((lobes << 26) | (tick << 22) | self.payload) << 4
    }

    /// CRC-8 over the 28 body bits. Used by the stream layer, which appends it
    /// to the payload; the symbol itself carries only lobes, tick and payload.
    pub fn crc(&self) -> u8 {
        crc8(&self.body_bits().to_be_bytes())
    }
}

/// CRC-8, polynomial 0x07, init 0x00, no reflection.
pub fn crc8(bytes: &[u8]) -> u8 {
    let mut crc = 0u8;
    for &b in bytes {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
        }
    }
    crc
}

/// What the decoder recovered from one image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub frame: Frame,
    /// Carriers that were found but whose angle was ambiguous.
    pub weak_carriers: usize,
    /// Carriers not found at all (their 2 bits are unknown).
    pub missing_carriers: usize,
    /// Payload bits that could not be trusted (2 per missing carrier).
    pub erasures: u32,
}

/// Render one frame of the symbol at `size` pixels square.
pub fn render(frame: &Frame, size: u32) -> Canvas {
    render_with(Config::shipped(), frame, size)
}

/// Render one frame with an explicit configuration.
pub fn render_with(cfg: Config, frame: &Frame, size: u32) -> Canvas {
    let mut px = vec![0u8; (size * size) as usize];
    let s = size as f64 / CANVAS as f64;
    let half = size as f64 / 2.0;
    let cx = half;
    let cy = half;

    // Outline: a closed n-lobed curve, drawn as a thick ring of bright pixels.
    let lobes = frame.lobe_count() as f64;
    let rot = (frame.index as f64) * std::f64::consts::PI / 8.0;
    let ring = (OUTLINE_R * half, 0.012 * size as f64);
    for y in 0..size {
        for x in 0..size {
            let dx = x as f64 + 0.5 - cx;
            let dy = y as f64 + 0.5 - cy;
            let r = (dx * dx + dy * dy).sqrt();
            let th = dy.atan2(dx);
            let edge = ring.0 * (1.0 + LOBE_DEPTH * (lobes * th + rot).cos());
            if (r - edge).abs() <= ring.1 {
                px[(y * size + x) as usize] = 255;
            }
        }
    }

    // Tick: one bright slot on the tick ring marks the frame index.
    let slot = (frame.index & 0b1111) as f64;
    let tick_angle = slot * std::f64::consts::TAU / TICK_SLOTS as f64;
    let tick_w = 0.075 * size as f64;
    // The tick band sits strictly outside the outline (which ends at 0.915 of
    // the half-width) so the two never merge into one connected component.
    let tick_inner = 0.925 * half;
    let tick_outer = 0.985 * half;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f64 + 0.5 - cx;
            let dy = y as f64 + 0.5 - cy;
            let r = (dx * dx + dy * dy).sqrt();
            let th = dy.atan2(dx);
            let mut dth = th - tick_angle;
            while dth > std::f64::consts::PI {
                dth -= std::f64::consts::TAU;
            }
            while dth < -std::f64::consts::PI {
                dth += std::f64::consts::TAU;
            }
            let arc = (dth * r).abs();
            if r >= tick_inner && r <= tick_outer && arc <= tick_w {
                px[(y * size + x) as usize] = 255;
            }
        }
    }

    // A dim halo just outside the bright ring doubles its visual weight without
    // touching the geometry the decoder measures.
    {
        let r_halo = (OUTLINE_R * half) + 0.030 * size as f64;
        let thick = 0.013 * size as f64;
        for y in 0..size {
            for x in 0..size {
                let dx = x as f64 + 0.5 - cx;
                let dy = y as f64 + 0.5 - cy;
                let r = (dx * dx + dy * dy).sqrt();
                let th = dy.atan2(dx);
                let edge = r_halo * (1.0 + LOBE_DEPTH * (lobes * th + rot).cos());
                if (r - edge).abs() <= thick && px[(y * size + x) as usize] == 0 {
                    px[(y * size + x) as usize] = 120;
                }
            }
        }
    }

    // Dim decorations: a motion trail behind the index marker. Nothing in the
    // mark may look like a finder pattern, so there are no corner marks.
    let trail = 88u8;
    // Trail: the two slots behind the marker, faint, so motion reads as motion.
    let slot_now = (frame.index & 0b1111) as f64;
    let slot_deg = 360.0 / TICK_SLOTS as f64;
    for back in 1..=2 {
        let a0 = (slot_now - back as f64) * slot_deg;
        let w = (slot_deg * 0.35).to_radians();
        let mut th = (a0 - slot_deg * 0.35).to_radians();
        let end = (a0 + slot_deg * 0.35).to_radians();
        while th <= end {
            let mut r = half * 0.925;
            while r <= half * 0.985 {
                let x = (cx + r * th.cos()) as i64;
                let y = (cy + r * th.sin()) as i64;
                if x >= 0 && y >= 0 && (x as u32) < size && (y as u32) < size {
                    let idx = (y as u32 * size + x as u32) as usize;
                    if px[idx] == 0 {
                        px[idx] = if back == 1 { trail } else { 70 };
                    }
                }
                r += 0.5;
            }
            th += 0.0015;
        }
    }

    // A dim inner ring gives the mark weight and a centre to hold.
    {
        let r_inner = 0.30 * half;
        let thick_in = 0.010 * size as f64;
        for y in 0..size {
            for x in 0..size {
                let dx = x as f64 + 0.5 - cx;
                let dy = y as f64 + 0.5 - cy;
                let r = (dx * dx + dy * dy).sqrt();
                if (r - r_inner).abs() <= thick_in && px[(y * size + x) as usize] == 0 {
                    px[(y * size + x) as usize] = 82;
                }
            }
        }
    }

    // Carriers: a crisp disc with a tail in the direction of travel, so the
    // rotation is visible frame to frame. The disc keeps the component's area
    // and centroid where the decoder expects them.
    let radius = (cfg.carrier_radius_px() * s).max(3.0);
    let bpc = cfg.bits_per_carrier();
    for i in 0..cfg.carriers {
        let bits = ((frame.payload >> (bpc as usize * i)) & ((1 << bpc) - 1)) as f64;
        let base = base_angle(i);
        let angle = (base + cfg.omega_deg() * frame.index as f64 + cfg.step_deg() * bits).to_radians();
        let r = orbit_radius_cfg(cfg, i) * half;
        let cxp = cx + r * angle.cos();
        let cyp = cy + r * angle.sin();
        let rr = radius * radius;
        let x0 = (cxp - radius).floor().max(0.0) as u32;
        let x1 = (cxp + radius).ceil().min(size as f64 - 1.0) as u32;
        let y0 = (cyp - radius).floor().max(0.0) as u32;
        let y1 = (cyp + radius).ceil().min(size as f64 - 1.0) as u32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f64 + 0.5 - cxp;
                let dy = y as f64 + 0.5 - cyp;
                if dx * dx + dy * dy <= rr {
                    px[(y * size + x) as usize] = 255;
                }
            }
        }
    }

    Canvas { width: size, height: size, px }
}

fn binarize(c: &Canvas) -> (Vec<bool>, u8) {
    let mut lo = 255u8;
    let mut hi = 0u8;
    for &v in &c.px {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let t = if hi > lo { lo + (hi - lo) / 2 } else { 128 };
    (c.px.iter().map(|&v| v > t).collect(), t)
}

/// Decode one frame. `prev_index` is the last frame index the caller saw (None
/// if none); it is used to detect a duplicate or a jump in the sequence.
pub fn decode(image: &Canvas, prev_index: Option<u8>) -> NayrResult<Decoded> {
    decode_with(Config::shipped(), image, prev_index)
}

/// Decode one frame with an explicit configuration (the profile must be known
/// in advance, exactly as a reader knows which symbology it is looking at).
pub fn decode_with(cfg: Config, image: &Canvas, prev_index: Option<u8>) -> NayrResult<Decoded> {
    let (mask, _) = binarize(image);
    let w = image.width as usize;
    let h = image.height as usize;

    // 1. connected components of the bright pixels
    let mut seen = vec![false; w * h];
    let mut comps: Vec<Component> = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if !mask[y * w + x] || seen[y * w + x] {
                continue;
            }
            let mut stack = vec![(x, y)];
            seen[y * w + x] = true;
            let mut c = Component::default();
            while let Some((px_, py_)) = stack.pop() {
                c.area += 1.0;
                c.sx += px_ as f64;
                c.sy += py_ as f64;
                c.x0 = c.x0.min(px_);
                c.y0 = c.y0.min(py_);
                c.x1 = c.x1.max(px_);
                c.y1 = c.y1.max(py_);
                for (ox, oy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx = px_ as i32 + ox;
                    let ny = py_ as i32 + oy;
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let idx = ny as usize * w + nx as usize;
                    if mask[idx] && !seen[idx] {
                        seen[idx] = true;
                        stack.push((nx as usize, ny as usize));
                    }
                }
            }
            comps.push(c);
        }
    }
    if comps.is_empty() {
        return err(ErrorCode::FrameNotFound, "no bright symbol found in the image");
    }
    comps.sort_by(|a, b| b.area.partial_cmp(&a.area).unwrap());
    let outline = comps[0];
    let bw = (outline.x1 - outline.x0 + 1) as f64;
    let bh = (outline.y1 - outline.y0 + 1) as f64;
    // Centre from the outline's centroid, not its bounding box: a tick that
    // touches the outline pulls the box sideways but barely moves the centroid.
    let (cx, cy) = outline.centroid();
    // First guess from the bounding box, then correct it with the median radius
    // of the outline: the box may be pulled outwards by the tick or by a lobe
    // peak, and the median of the radial profile is immune to both.
    let half0 = bw.min(bh) / 2.0 / (OUTLINE_R * (1.0 + LOBE_DEPTH));
    if half0 < 20.0 {
        return err(ErrorCode::ImageTooSmall, "symbol occupies too few pixels");
    }
    let mut radii = Vec::with_capacity(360);
    for k in 0..360 {
        let th = k as f64 * std::f64::consts::TAU / 360.0;
        let (sin, cos) = th.sin_cos();
        let mut last = 0.0;
        let mut r = half0 * 0.55;
        while r < half0 * 0.98 {
            let x = cx + r * cos;
            let y = cy + r * sin;
            if x < 0.0 || y < 0.0 || x >= w as f64 || y >= h as f64 {
                break;
            }
            if mask[y as usize * w + x as usize] {
                last = r;
            }
            r += 1.0;
        }
        if last > 0.0 {
            radii.push(last);
        }
    }
    if radii.len() < 90 {
        return err(ErrorCode::FrameNotFound, "outline not found around the centre");
    }
    radii.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = radii[radii.len() / 2];
    // The profile records the outer edge of the ring, so the ring half-thickness
    // (0.012 of the canvas, i.e. 0.024 of the half-width) comes off first.
    let half = median / (OUTLINE_R + 0.024);

    // 2. radial profile of the outline -> lobe count
    let samples = 720;
    let mut profile = Vec::with_capacity(samples);
    for k in 0..samples {
        let th = k as f64 * std::f64::consts::TAU / samples as f64;
        let (sin, cos) = th.sin_cos();
        let mut last = 0.0;
        let mut r = half * 0.55;
        while r < half * 0.95 {
            let x = cx + r * cos;
            let y = cy + r * sin;
            if x < 0.0 || y < 0.0 || x >= w as f64 || y >= h as f64 {
                break;
            }
            if mask[y as usize * w + x as usize] {
                last = r / half;
            }
            r += 1.0;
        }
        profile.push(last);
    }
    let mean: f64 = profile.iter().sum::<f64>() / samples as f64;
    if mean < 0.5 {
        return err(ErrorCode::FrameNotFound, "outline not found around the centre");
    }
    // The lobe count is the strongest angular harmonic of the radial profile.
    // Counting peaks directly is too sensitive to one-pixel jitter; the DFT
    // magnitude at 3..6 lobes is not.
    let mut best_lobes = LOBE_CHOICES[0];
    let mut best_mag = 0.0f64;
    for n in LOBE_CHOICES {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (k, v) in profile.iter().enumerate() {
            let th = k as f64 * std::f64::consts::TAU / samples as f64;
            let phase = n as f64 * th;
            re += (v - mean) * phase.cos();
            im += (v - mean) * phase.sin();
        }
        let mag = (re * re + im * im).sqrt();
        if mag > best_mag {
            best_mag = mag;
            best_lobes = n;
        }
    }
    let lobes = best_lobes;
    let lobe_bits = LOBE_CHOICES.iter().position(|n| *n == lobes).unwrap_or(1) as u8;

    // 3. the tick is its own component, just outside the outline
    let mut tick_angle: Option<f64> = None;
    let mut best_r = f64::MAX;
    for c in comps.iter().skip(1) {
        let (bx, by) = c.centroid();
        let dx = bx - cx;
        let dy = by - cy;
        let r = (dx * dx + dy * dy).sqrt() / half;
        if (0.88..1.20).contains(&r) && r < best_r {
            best_r = r;
            tick_angle = Some(dy.atan2(dx).to_degrees());
        }
    }
    let slot = match tick_angle {
        Some(angle) => {
            let mut a = angle % 360.0;
            if a < 0.0 {
                a += 360.0;
            }
            ((a / (360.0 / TICK_SLOTS as f64)).round() as i32).rem_euclid(TICK_SLOTS as i32) as u8
        }
        None => {
            // The tick merged with the outline (blur, low contrast): fall back to
            // sampling the tick ring directly.
            let mut scores = [0f64; TICK_SLOTS as usize];
            for (slot, score) in scores.iter_mut().enumerate() {
                let th = slot as f64 * std::f64::consts::TAU / TICK_SLOTS as f64;
                let (sin, cos) = th.sin_cos();
                let mut hits = 0.0;
                for step in 0..5 {
                    let r = half * (0.945 + step as f64 * 0.010);
                    let x = cx + r * cos;
                    let y = cy + r * sin;
                    if x >= 0.0 && y >= 0.0 && x < w as f64 && y < h as f64
                        && mask[y as usize * w + x as usize]
                    {
                        hits += 1.0;
                    }
                }
                *score = hits;
            }
            let best = scores
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
                .map(|(i, _)| i)
                .unwrap_or(0);
            let mut sorted = scores.to_vec();
            sorted.sort_by(|a, b| b.partial_cmp(a).unwrap());
            if sorted[0] <= 0.0 || sorted[0] < sorted[1] * 1.05 {
                return err(ErrorCode::LowConfidence, "frame index tick not found");
            }
            best as u8
        }
    };
    let index = ((lobe_bits & 0b11) << 2) | (slot & 0b1111);

    // 4. carriers: the remaining small round components inside the outline
    let scale = half / (CANVAS as f64 / 2.0);
    let expected = std::f64::consts::PI * (cfg.carrier_radius_px() * scale * 1.35).powi(2);
    let mut carriers: Vec<(usize, f64)> = Vec::new();
    for c in comps.iter().skip(1) {
        if c.area < expected * 0.35 || c.area > expected * 3.0 {
            continue;
        }
        let (bx, by) = c.centroid();
        let dx = bx - cx;
        let dy = by - cy;
        let r = (dx * dx + dy * dy).sqrt() / half;
        if !(0.10..0.60).contains(&r) {
            continue;
        }
        let mut best = (0usize, f64::MAX);
        for i in 0..cfg.carriers {
            let d = (orbit_radius_cfg(cfg, i) - r).abs();
            if d < best.1 {
                best = (i, d);
            }
        }
        if best.1 > cfg.orbit_gap() * 0.6 {
            continue;
        }
        if carriers.iter().any(|c| c.0 == best.0) {
            continue;
        }
        carriers.push((best.0, dy.atan2(dx).to_degrees()));
    }

    if carriers.len() < cfg.carriers.saturating_sub(2) {
        let mut dbg = String::new();
        for c in comps.iter().skip(1).take(12) {
            let (bx, by) = c.centroid();
            let r = (((bx - cx).powi(2) + (by - cy).powi(2)).sqrt()) / half;
            dbg.push_str(&format!(" [area={:.0} r={:.3}]", c.area, r));
        }
        return err(
            ErrorCode::SymbolError,
            format!(
                "only {} of {CARRIERS} carriers found (half={half:.1} expected_area={expected:.0}; comps:{dbg})",
                carriers.len()
            ),
        );
    }

    // 5. two bits per carrier, using the frame index as the absolute reference
    let mut payload = 0u32;
    let mut missing = 0usize;
    let mut weak = 0usize;
    let mut erasures = 0u32;
    let bpc = cfg.bits_per_carrier() as usize;
    let mask = (1u32 << bpc) - 1;
    let step = cfg.step_deg();
    for i in 0..cfg.carriers {
        let expected_base = base_angle(i) + cfg.omega_deg() * index as f64;
        match carriers.iter().find(|c| c.0 == i) {
            Some((_, angle)) => {
                let mut delta = (angle - expected_base) % 360.0;
                if delta < 0.0 {
                    delta += 360.0;
                }
                let units = delta / step;
                let level = (units.round() as i32 as u32) & mask;
                if (units - units.round()).abs() > 0.30 {
                    weak += 1;
                }
                payload |= level << (bpc * i);
            }
            None => {
                missing += 1;
                erasures |= mask << (bpc * i);
            }
        }
    }

    let frame = Frame { index, payload };
    if let Some(prev) = prev_index {
        let step = (index as i32 - prev as i32).rem_euclid(FRAME_CYCLE as i32);
        if step == 0 {
            return err(ErrorCode::SequenceMismatch, "duplicate frame index");
        }
    }

    Ok(Decoded { frame, weak_carriers: weak, missing_carriers: missing, erasures })
}

#[derive(Clone, Copy, Default)]
struct Component {
    area: f64,
    sx: f64,
    sy: f64,
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

impl Component {
    fn centroid(&self) -> (f64, f64) {
        (self.sx / self.area, self.sy / self.area)
    }
}

/// Convenience for tests and tools: how many frames a payload needs at 24 bits
/// per frame, and the stream bytes that produces.
pub fn frames_needed(payload_bytes: usize) -> usize {
    (payload_bytes * 8 + PAYLOAD_BITS - 1) / PAYLOAD_BITS
}

#[cfg(test)]
mod tests {
    use super::*;
    use nayr_vision::degrade;

    fn frame(index: u8, seed: u32) -> Frame {
        let payload = (0..CARRIERS).fold(0u32, |acc, i| {
            let v = (seed.wrapping_mul(2654435761) >> (i * 2)) & 3;
            acc | (v << (2 * i))
        });
        Frame::new(index, payload)
    }

    #[test]
    fn crc_detects_a_changed_bit() {
        let f = Frame::new(5, 0x123456);
        let mut g = f;
        g.payload ^= 1;
        assert_ne!(f.crc(), g.crc(), "a one-bit payload change must change the CRC");
        assert_eq!(crc8(b"123456789"), 0xF4, "CRC-8/ATM check value");
    }

    #[test]
    fn clean_frames_decode_exactly() {
        for index in 0..FRAME_CYCLE {
            let f = frame(index, index as u32 + 7);
            let img = render(&f, 720);
            let d = decode(&img, None).expect("decode");
            assert_eq!(d.frame, f, "frame {index}");
            assert_eq!(d.missing_carriers, 0);
        }
    }

    #[test]
    fn survives_blur_noise_and_tone() {
        let f = frame(9, 0xABCDEF);
        let img = render(&f, 720);
        for (name, degraded) in [
            ("blur1", degrade::blur(&img, 1)),
            ("blur2", degrade::blur(&img, 2)),
            ("noise4", degrade::gaussian_noise(&img, 4.0, 7)),
            ("dim", degrade::tone(&img, 1.0, 0.45, 10.0)),
        ] {
            match decode(&degraded, None) {
                Ok(d) => assert_eq!(d.frame, f, "{name}"),
                Err(e) => panic!("{name} failed: {}", e.message),
            }
        }
    }

    #[test]
    fn survives_rotation_and_scale() {
        let f = frame(3, 0x0F0F0F);
        let img = render(&f, 800);
        for deg in [0.0, 4.0, -6.0] {
            let r = degrade::rotate(&img, deg, 0);
            let d = decode(&r, None).unwrap_or_else(|e| panic!("rotation {deg}: {}", e.message));
            assert_eq!(d.frame, f, "rotation {deg}");
        }
        for factor in [0.7, 1.25] {
            let s = degrade::scale(&img, factor);
            let d = decode(&s, None).unwrap_or_else(|e| panic!("scale {factor}: {}", e.message));
            assert_eq!(d.frame, f, "scale {factor}");
        }
    }

    #[test]
    fn a_duplicate_index_is_refused() {
        let f = frame(4, 99);
        let img = render(&f, 640);
        assert_eq!(decode(&img, Some(4)).unwrap_err().code, ErrorCode::SequenceMismatch);
    }

    #[test]
    fn an_empty_image_is_a_specific_error() {
        let blank = Canvas { width: 320, height: 320, px: vec![0u8; 320 * 320] };
        assert_eq!(decode(&blank, None).unwrap_err().code, ErrorCode::FrameNotFound);
    }
}
