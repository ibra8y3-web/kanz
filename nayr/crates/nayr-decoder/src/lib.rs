//! # NAYR Decoder Engine
//!
//! Turns a rectified NAYR image back into wire bytes: determine orientation,
//! read the visual header, measure every payload cell, quantise the measured
//! dot position and radius back into a 5-bit symbol, undo the cell
//! permutation, repair the Reed-Solomon blocks and unpack the NVGF container.
//!
//! Every stage reports what it actually did: how many bytes the ECC repaired,
//! how much margin the symbol decisions had, which rotation was chosen. Nothing
//! is guessed: if the header does not match the expected profile, or the
//! correction fails, decoding stops with an error code (spec §8, §11.1).

use nayr_core::{err, ErrorCode, NayrResult};
use nayr_geometry::{
    Layout, SymbolOrder, BITS_PER_CELL, CONSTELLATION, RADIUS_BIT_SHIFT,
};
use nayr_profiles::{StaticProfile, CONTAINER_HEADER_LEN, CONTAINER_MAGIC, CONTAINER_VERSION};
use nayr_recovery::decode_blocks;
use nayr_render::Canvas;
use nayr_vision::ops::{detect_frame, rectify};

/// Pixels per cell used when rectifying a capture. Higher than typical screen
/// resolution on purpose: it gives the centroid estimator sub-pixel resolution
/// without inventing detail (the rectification is a bilinear resample).
pub const CANONICAL_PX_PER_CELL: u32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisualHeader {
    pub profile_id: u8,
    pub profile_version: u8,
    pub frame_tag: u16,
    pub ecc_id: u8,
    pub reserved: u8,
}

impl VisualHeader {
    pub fn to_bits(self) -> u32 {
        ((self.profile_id as u32 & 0x0F) << 28)
            | ((self.profile_version as u32 & 0x0F) << 24)
            | ((self.frame_tag as u32) << 8)
            | ((self.ecc_id as u32 & 0x0F) << 4)
            | (self.reserved as u32 & 0x0F)
    }

    pub fn from_bits(v: u32) -> VisualHeader {
        VisualHeader {
            profile_id: ((v >> 28) & 0x0F) as u8,
            profile_version: ((v >> 24) & 0x0F) as u8,
            frame_tag: ((v >> 8) & 0xFFFF) as u16,
            ecc_id: ((v >> 4) & 0x0F) as u8,
            reserved: (v & 0x0F) as u8,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DecodedFrame {
    /// NAYR/1 wire bytes recovered from the image (header + body + CRC).
    pub frame_bytes: Vec<u8>,
    pub header: VisualHeader,
    pub rotation: u8,
    pub corrected_bytes: usize,
    /// Mean distance from the chosen constellation point to the runner-up,
    /// in cell units. A low value means the symbols were ambiguous.
    pub mean_symbol_margin: f64,
    pub frame_confidence: f64,
}

fn cell_window_darkness(
    img: &Canvas,
    layout: &Layout,
    s: f64,
    x: f64,
    y: f64,
    rotation: u8,
    margin: f64,
) -> f64 {
    let steps = 8;
    let mut sum = 0.0;
    let mut n = 0.0;
    let lo = margin;
    let hi = 1.0 - margin;
    for iy in 0..steps {
        for ix in 0..steps {
            let fx = x + lo + (hi - lo) * (ix as f64 + 0.5) / steps as f64;
            let fy = y + lo + (hi - lo) * (iy as f64 + 0.5) / steps as f64;
            let (rx, ry) = layout.rotate_cell(fx, fy, rotation);
            let px = (rx * s) as u32;
            let py = (ry * s) as u32;
            sum += (255 - img.get(px, py)) as f64 / 255.0;
            n += 1.0;
        }
    }
    sum / n
}

/// Measure one payload cell: background-subtracted ink sum and centroid in
/// logical cell units.
///
/// The baseline subtraction matters more than it looks. Dim screens, additive
/// sensor noise and blur all raise the darkness of the *whole* cell, and a raw
/// weighted centroid then collapses towards the cell centre, which destroys the
/// very offset that carries the data. Subtracting each cell's own 10th
/// percentile darkness leaves only the dot.
fn measure_cell(
    img: &Canvas,
    layout: &Layout,
    s: f64,
    x: f64,
    y: f64,
    rotation: u8,
    buf: &mut Vec<f32>,
) -> (f64, f64, f64) {
    let steps = CANONICAL_PX_PER_CELL;
    let margin = 0.05;
    let lo = margin;
    let hi = 1.0 - margin;
    buf.clear();
    let mut min = f32::MAX;
    let mut max = f32::MIN;
    for iy in 0..steps {
        for ix in 0..steps {
            let fx = x + lo + (hi - lo) * (ix as f64 + 0.5) / steps as f64;
            let fy = y + lo + (hi - lo) * (iy as f64 + 0.5) / steps as f64;
            let (rx, ry) = layout.rotate_cell(fx, fy, rotation);
            let px = (rx * s) as u32;
            let py = (ry * s) as u32;
            let d = (255 - img.get(px, py)) as f32 / 255.0;
            buf.push(d);
            min = min.min(d);
            max = max.max(d);
        }
    }
    let baseline = percentile(buf, 0.10, min, max);
    let mut sum = 0.0;
    let mut wx = 0.0;
    let mut wy = 0.0;
    let mut i = 0usize;
    for iy in 0..steps {
        for ix in 0..steps {
            let fx = x + lo + (hi - lo) * (ix as f64 + 0.5) / steps as f64;
            let fy = y + lo + (hi - lo) * (iy as f64 + 0.5) / steps as f64;
            let d = (buf[i] - baseline).max(0.0) as f64;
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

/// Value at the given quantile of a sample buffer, estimated with a 64-bin
/// histogram so no sort is needed per cell.
fn percentile(buf: &[f32], q: f64, min: f32, max: f32) -> f32 {
    if buf.is_empty() || max - min < 1e-6 {
        return min;
    }
    const BINS: usize = 64;
    let mut hist = [0u32; BINS];
    let scale = (BINS - 1) as f32 / (max - min);
    for &v in buf {
        let b = ((v - min) * scale).round() as usize;
        hist[b.min(BINS - 1)] += 1;
    }
    let target = (q * buf.len() as f64).round() as u32;
    let mut acc = 0u32;
    for (i, &c) in hist.iter().enumerate() {
        acc += c;
        if acc >= target.max(1) {
            return min + i as f32 / scale;
        }
    }
    max
}


/// Split ink sums into up to three levels: empty cell, small dot, large dot.
///
/// A single Otsu split breaks as soon as part of the frame is blank (an
/// occluded patch, glare, a tear): the strongest variance is then
/// blank-versus-inked, and every small dot would be read as a large one. Three
/// k-means centres keep the radius decision correct in both cases.
fn three_level_split(values: &[f64]) -> (f64, f64) {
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
    if centers[0] < centers[2] * 0.3 {
        (mid(centers[0], centers[1]), mid(centers[1], centers[2]))
    } else {
        (0.0, mid(centers[0], centers[2]))
    }
}

/// Otsu split of a set of measurements into two classes; returns the midpoint.
fn otsu_split(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let max = values.iter().cloned().fold(f64::MIN, f64::max);
    if max <= 0.0 {
        return 0.0;
    }
    let bins = 128usize;
    let mut hist = vec![0u64; bins];
    for &v in values {
        let b = ((v / max) * (bins - 1) as f64).round() as usize;
        hist[b.min(bins - 1)] += 1;
    }
    let total: f64 = values.len() as f64;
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

/// Choose the rotation hypothesis with the strongest orientation evidence.
fn choose_rotation(img: &Canvas, layout: &Layout, profile: StaticProfile, s: f64) -> (u8, f64) {
    let mut best = (0u8, f64::MIN);
    for k in 0..4u8 {
        let mut score = 0.0;
        // Orientation markers: a 2x2 block top-left, single dots top-right and
        // bottom-left, nothing bottom-right.
        for (mx, my, ms) in layout.markers() {
            if ms == 0 {
                continue;
            }
            let d = cell_window_darkness(img, layout, s, mx as f64, my as f64, k, 0.15);
            let _ = d;
            let mut total = 0.0;
            for dy in 0..ms {
                for dx in 0..ms {
                    total += cell_window_darkness(img, layout, s, mx as f64 + dx as f64, my as f64 + dy as f64, k, 0.2);
                }
            }
            score += total / (ms * ms) as f64;
        }
        // Bottom-right must be empty.
        let br = cell_window_darkness(img, layout, s, (layout.width() - 2) as f64, (layout.height() - 2) as f64, k, 0.2);
        score -= br;
        // Sync ticks: alternating cells in the first inner row.
        let mut hits = 0.0;
        let mut n = 0.0;
        for c in 0..profile.cols {
            let x = nayr_geometry::EDGE as f64 + c as f64;
            let y = nayr_geometry::EDGE as f64;
            let d = cell_window_darkness(img, layout, s, x, y, k, 0.2);
            let expect = if layout.sync_dark(c) { 1.0 } else { 0.0 };
            hits += 1.0 - (d - expect).abs();
            n += 1.0;
        }
        score += hits / n;
        if score > best.1 {
            best = (k, score);
        }
    }
    best
}

/// Decode a static NAYR image.
pub fn decode_static(image: &Canvas, profile: StaticProfile) -> NayrResult<DecodedFrame> {
    profile.validate()?;
    let layout = Layout::new(profile);
    let det = detect_frame(image)?;
    let s = CANONICAL_PX_PER_CELL;
    let rect = rectify(
        image,
        &det.quad,
        layout.width() as u32 * s,
        layout.height() as u32 * s,
    );
    let sf = s as f64;
    let (rotation, _rot_score) = choose_rotation(&rect, &layout, profile, sf);

    // Visual header.
    let mut bits = 0u32;
    for b in 0..nayr_geometry::HEADER_BITS {
        let (hx, hy) = layout.header_bit_cell(b);
        let d = cell_window_darkness(&rect, &layout, sf, hx as f64, hy as f64, rotation, 0.25);
        bits = (bits << 1) | if d > 0.5 { 1 } else { 0 };
    }
    let vh = VisualHeader::from_bits(bits);
    if vh.reserved != 0 {
        return err(
            ErrorCode::SymbolError,
            format!("visual header reserved field is {} (must be 0)", vh.reserved),
        );
    }
    if vh.profile_id != profile.id || vh.profile_version != profile.version {
        return err(
            ErrorCode::ProfileMismatch,
            format!(
                "image declares profile {}.{} but decoding expects {}.{}",
                vh.profile_id, vh.profile_version, profile.id, profile.version
            ),
        );
    }
    let expected_ecc = nayr_render::ecc_id(profile);
    if vh.ecc_id != expected_ecc {
        return err(
            ErrorCode::ProfileMismatch,
            format!("image declares ECC id {} but the profile uses {}", vh.ecc_id, expected_ecc),
        );
    }

    // Payload cells.
    let (ox, oy) = layout.payload_origin();
    let cells = profile.cells();
    let mut symbols = vec![0u8; cells];
    let mut sums = vec![0.0f64; cells];
    let mut positions = vec![(0.0f64, 0.0f64); cells];
    let mut margin_total = 0.0f64;
    let mut buf: Vec<f32> = Vec::with_capacity((CANONICAL_PX_PER_CELL * CANONICAL_PX_PER_CELL) as usize);
    for idx in 0..cells {
        let (row, col) = layout.payload_coords(idx);
        let x = ox + col as f64;
        let y = oy + row as f64;
        let (sum, cx, cy) = measure_cell(&rect, &layout, sf, x, y, rotation, &mut buf);
        sums[idx] = sum;
        positions[idx] = (cx - (x + 0.5), cy - (y + 0.5));
    }
    let (ink_threshold, radius_threshold) = three_level_split(&sums);
    let _ = otsu_split(&sums);
    for idx in 0..cells {
        let (dx, dy) = positions[idx];
        let mut best = (0usize, f64::MAX);
        let mut second = f64::MAX;
        for (i, (px, py)) in CONSTELLATION.iter().enumerate() {
            let d = (dx - px).powi(2) + (dy - py).powi(2);
            if d < best.1 {
                second = best.1;
                best = (i, d);
            } else if d < second {
                second = d;
            }
        }
        margin_total += second.sqrt() - best.1.sqrt();
        let mut symbol = best.0 as u8;
        if sums[idx] > radius_threshold && sums[idx] > ink_threshold {
            symbol |= 1 << RADIUS_BIT_SHIFT;
        }
        symbols[idx] = symbol;
    }
    let mean_symbol_margin = margin_total / cells as f64;

    let order = SymbolOrder::new(profile);
    let mut payload = order.symbols_to_bytes(&symbols, BITS_PER_CELL);

    // Error correction over the whole byte area.
    let corrected = decode_blocks(
        &mut payload,
        profile.rs_blocks as usize,
        profile.rs_parity as usize,
    )?;

    // Container.
    if payload.len() < CONTAINER_HEADER_LEN || payload[0..4] != CONTAINER_MAGIC {
        return err(ErrorCode::SymbolError, "NVGF container magic is missing after error correction");
    }
    if payload[4] != profile.id {
        return err(
            ErrorCode::ProfileMismatch,
            format!("container profile id {} does not match {}", payload[4], profile.id),
        );
    }
    if payload[5] != CONTAINER_VERSION {
        return err(
            ErrorCode::UnsupportedVersion,
            format!("container version {} is not supported", payload[5]),
        );
    }
    let frame_len = u16::from_be_bytes([payload[6], payload[7]]) as usize;
    if frame_len == 0 || frame_len > profile.frame_capacity() {
        return err(
            ErrorCode::SymbolError,
            format!("container declares a frame of {} bytes (capacity {})", frame_len, profile.frame_capacity()),
        );
    }
    let frame_bytes = payload[CONTAINER_HEADER_LEN..CONTAINER_HEADER_LEN + frame_len].to_vec();

    Ok(DecodedFrame {
        frame_bytes,
        header: vh,
        rotation,
        corrected_bytes: corrected,
        mean_symbol_margin,
        frame_confidence: det.confidence,
    })
}

/// Decode a PNG image.
pub fn decode_static_png(bytes: &[u8], profile: StaticProfile, max_dim: u32) -> NayrResult<DecodedFrame> {
    let img = nayr_vision::read_png(bytes, max_dim)?;
    decode_static(&img, profile)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nayr_profiles::NVGF_STATIC_1;
    use nayr_render::{render_static, RenderOptions};

    fn frame(len: usize) -> Vec<u8> {
        let mut out =
            nayr_wire::FrameHeader::new(nayr_wire::MessageType::Data, [9u8; 16], 1, 0, 1, 0, len as u32)
                .encode()
                .to_vec();
        out.extend_from_slice(&(0..len).map(|i| (i * 17 % 251) as u8).collect::<Vec<u8>>());
        let crc = nayr_wire::crc32c(&out);
        out.extend_from_slice(&crc.to_be_bytes());
        out
    }

    #[test]
    fn header_bits_roundtrip() {
        let h = VisualHeader { profile_id: 1, profile_version: 1, frame_tag: 0xBEEF, ecc_id: 1, reserved: 0 };
        assert_eq!(VisualHeader::from_bits(h.to_bits()), h);
    }

    #[test]
    fn decodes_its_own_render() {
        let p = NVGF_STATIC_1;
        let f = frame(120);
        let r = render_static(p, &f, RenderOptions { target_width_px: 900 }).unwrap();
        let d = decode_static(&r.canvas, p).unwrap();
        assert_eq!(d.frame_bytes, f);
        assert_eq!(d.rotation, 0);
        assert_eq!(d.corrected_bytes, 0);
        assert!(d.mean_symbol_margin > 0.05, "margin {}", d.mean_symbol_margin);
        assert_eq!(d.header.frame_tag, 0);
    }

    #[test]
    fn decodes_rotated_images() {
        let p = NVGF_STATIC_1;
        let f = frame(64);
        let r = render_static(p, &f, RenderOptions { target_width_px: 800 }).unwrap();
        for deg in [90.0, 180.0, 270.0] {
            let rotated = nayr_vision::degrade::rotate(&r.canvas, deg, 255);
            let d = decode_static(&rotated, p).unwrap_or_else(|e| panic!("rotation {}: {}", deg, e));
            assert_eq!(d.frame_bytes, f, "rotation {}", deg);
        }
    }

    #[test]
    fn wrong_profile_is_rejected() {
        let p = NVGF_STATIC_1;
        let r = render_static(p, &frame(32), RenderOptions { target_width_px: 700 }).unwrap();
        let mut other = p;
        other.id = 2;
        other.name = "NVGF-STATIC-2";
        assert_eq!(decode_static(&r.canvas, other).unwrap_err().code, ErrorCode::ProfileMismatch);
    }
}
