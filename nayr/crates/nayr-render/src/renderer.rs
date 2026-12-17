//! Static frame renderer: NVGF container -> symbols -> dots on a canvas.

use crate::canvas::{Canvas, BLACK, WHITE};
use crate::png::encode_gray;
use nayr_core::{err, ErrorCode, NayrResult};
use nayr_geometry::{Layout, SymbolOrder, BITS_PER_CELL, QUIET_CELLS, RADIUS_BIT_SHIFT};
use nayr_profiles::{StaticProfile, CONTAINER_HEADER_LEN, CONTAINER_MAGIC, CONTAINER_VERSION};
use nayr_recovery::encode_blocks;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOptions {
    /// Requested canvas width in pixels; the real size is rounded down to a
    /// whole number of pixels per cell and then padded by the quiet zone.
    pub target_width_px: u32,
}

impl Default for RenderOptions {
    fn default() -> Self {
        RenderOptions { target_width_px: 1024 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub canvas: Canvas,
    pub px_per_cell: u32,
    pub quiet_cells: u16,
}

/// Build the NVGF container: 8-byte header, NAYR frame, zero padding, then
/// Reed-Solomon parity over the whole byte area.
pub fn container_bytes(profile: StaticProfile, frame: &[u8]) -> NayrResult<Vec<u8>> {
    if frame.len() > profile.frame_capacity() {
        return err(
            ErrorCode::LimitExceeded,
            format!(
                "frame of {} bytes does not fit {} (capacity {} bytes)",
                frame.len(),
                profile.name,
                profile.frame_capacity()
            ),
        );
    }
    let mut data = vec![0u8; profile.data_bytes()];
    data[0..4].copy_from_slice(&CONTAINER_MAGIC);
    data[4] = profile.id;
    data[5] = CONTAINER_VERSION;
    data[6..8].copy_from_slice(&(frame.len() as u16).to_be_bytes());
    data[CONTAINER_HEADER_LEN..CONTAINER_HEADER_LEN + frame.len()].copy_from_slice(frame);
    encode_blocks(&data, profile.rs_blocks as usize, profile.rs_parity as usize)
}

/// Render one static NAYR frame (wire bytes) into an image.
pub fn render_static(profile: StaticProfile, frame: &[u8], opts: RenderOptions) -> NayrResult<Rendered> {
    profile.validate()?;
    let layout = Layout::new(profile);
    let cells_total = layout.canvas_cells() as u32;
    let px_per_cell = (opts.target_width_px / cells_total).max(3);
    let size = px_per_cell * cells_total;
    if size > 4096 {
        return err(ErrorCode::ImageTooLarge, format!("render size {} px exceeds 4096", size));
    }
    let payload = container_bytes(profile, frame)?;
    let order = SymbolOrder::new(profile);
    let symbols = order.bytes_to_symbols(&payload, BITS_PER_CELL);

    let mut canvas = Canvas::new(size, size, WHITE);
    let q = QUIET_CELLS as f64;
    let cell = px_per_cell as f64;
    let (ox, oy) = (q, q);
    let w = layout.width() as f64;
    let h = layout.height() as f64;

    let x0 = ox * cell;
    let y0 = oy * cell;
    let x1 = (ox + w) * cell;
    let y1 = (oy + h) * cell;
    canvas.fill_rect(x0, y0, x1, y0 + cell, BLACK);
    canvas.fill_rect(x0, y1 - cell, x1, y1, BLACK);
    canvas.fill_rect(x0, y0, x0 + cell, y1, BLACK);
    canvas.fill_rect(x1 - cell, y0, x1, y1, BLACK);

    for (mx, my, ms) in layout.markers() {
        if ms == 0 {
            continue;
        }
        let (mx, my, ms) = (mx as f64, my as f64, ms as f64);
        canvas.fill_rect((ox + mx) * cell, (oy + my) * cell, (ox + mx + ms) * cell, (oy + my + ms) * cell, BLACK);
    }

    for c in 0..profile.cols {
        if layout.sync_dark(c) {
            let x = ox + nayr_geometry::EDGE as f64 + c as f64;
            let y = oy + nayr_geometry::EDGE as f64;
            canvas.fill_rect(x * cell, y * cell, (x + 1.0) * cell, (y + 1.0) * cell, BLACK);
        }
    }
    for b in 0..nayr_geometry::HEADER_BITS {
        let (hx, hy) = layout.header_bit_cell(b);
        if header_bit(profile, b) {
            canvas.fill_rect(
                (ox + hx as f64) * cell,
                (oy + hy as f64) * cell,
                (ox + hx as f64 + 1.0) * cell,
                (oy + hy as f64 + 1.0) * cell,
                BLACK,
            );
        }
    }

    for idx in 0..profile.cells() {
        let (row, col) = layout.payload_coords(idx);
        let (cx, cy, r) = layout.dot(row, col, symbols[idx]);
        canvas.fill_disc((ox + cx) * cell, (oy + cy) * cell, r * cell, BLACK);
    }

    Ok(Rendered { canvas, px_per_cell, quiet_cells: QUIET_CELLS })
}

/// The 32 visual header bits: profile id (4), profile version (4), frame tag
/// (16), ECC id (4), reserved (4, always zero).
pub fn header_bits_value(profile: StaticProfile, frame_tag: u16, ecc: u8) -> u32 {
    let mut v: u32 = 0;
    v |= (profile.id as u32 & 0x0F) << 28;
    v |= (profile.version as u32 & 0x0F) << 24;
    v |= (frame_tag as u32) << 8;
    v |= (ecc as u32 & 0x0F) << 4;
    v
}

/// ECC identifier written in the visual header.
pub fn ecc_id(profile: StaticProfile) -> u8 {
    match (profile.rs_blocks, profile.rs_parity) {
        (4, 22) => 1,
        (2, 28) => 2,
        (5, 20) => 3,
        _ => 0,
    }
}

fn header_bit(profile: StaticProfile, b: usize) -> bool {
    let v = header_bits_value(profile, 0, ecc_id(profile));
    (v >> (31 - b as u32)) & 1 != 0
}

/// Render and encode as PNG in one step.
pub fn render_static_png(profile: StaticProfile, frame: &[u8], opts: RenderOptions) -> NayrResult<Vec<u8>> {
    let r = render_static(profile, frame, opts)?;
    Ok(encode_gray(r.canvas.width, r.canvas.height, &r.canvas.px))
}

pub fn symbol_bits() -> u8 {
    BITS_PER_CELL
}

pub fn radius_bit_shift() -> u8 {
    RADIUS_BIT_SHIFT
}

#[cfg(test)]
mod tests {
    use super::*;
    use nayr_profiles::NVGF_STATIC_1;

    fn dummy_frame(len: usize) -> Vec<u8> {
        let mut h = nayr_wire::FrameHeader::new(nayr_wire::MessageType::Data, [7u8; 16], 1, 0, 1, 0, len as u32);
        h.flags = nayr_wire::flags::FINAL;
        nayr_wire::Frame::new(h, vec![0x5A; len]).encode()
    }

    #[test]
    fn container_layout_and_capacity() {
        let p = NVGF_STATIC_1;
        let frame = dummy_frame(100);
        let payload = container_bytes(p, &frame).unwrap();
        assert_eq!(payload.len(), p.payload_bytes());
        assert_eq!(&payload[0..4], b"NVG1");
        assert_eq!(payload[4], p.id);
        assert_eq!(payload[5], CONTAINER_VERSION);
        assert_eq!(u16::from_be_bytes([payload[6], payload[7]]) as usize, frame.len());
        assert_eq!(&payload[8..8 + frame.len()], &frame[..]);
        assert!(payload[8 + frame.len()..p.data_bytes()].iter().all(|&b| b == 0));
        let too_big = vec![0u8; p.frame_capacity() + 1];
        assert_eq!(container_bytes(p, &too_big).unwrap_err().code, ErrorCode::LimitExceeded);
    }

    #[test]
    fn render_is_deterministic_and_sized() {
        let p = NVGF_STATIC_1;
        let frame = dummy_frame(64);
        let a = render_static(p, &frame, RenderOptions { target_width_px: 1024 }).unwrap();
        let b = render_static(p, &frame, RenderOptions { target_width_px: 1024 }).unwrap();
        assert_eq!(a.canvas, b.canvas);
        assert_eq!(a.canvas.width, a.canvas.height);
        assert_eq!(a.px_per_cell, 1024 / 42);
        assert!(a.canvas.mean() > 150.0, "frame should be mostly light");
    }

    #[test]
    fn different_frames_render_differently() {
        let p = NVGF_STATIC_1;
        let a = render_static(p, &dummy_frame(50), RenderOptions { target_width_px: 512 }).unwrap();
        let mut f2 = dummy_frame(50);
        f2[60] ^= 0xFF;
        let b = render_static(p, &f2, RenderOptions { target_width_px: 512 }).unwrap();
        assert_ne!(a.canvas.px, b.canvas.px);
    }
}
