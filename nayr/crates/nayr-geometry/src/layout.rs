//! NVGF-STATIC-1 geometric layout.
//!
//! All coordinates are in *cell units*; the renderer and the vision engine
//! multiply by the current pixels-per-cell. The code area is square
//! (`W == H == cols + 2*EDGE`) so that the four 90-degree rotations of a
//! captured image can be tested with one coordinate transform each.
//!
//! ```text
//! ring 0            solid black border (frame outline, quad detection)
//! ring 1..2         white gap; orientation markers live here
//!                     top-left      2x2 solid block
//!                     top-right     1x1 dot
//!                     bottom-left   1x1 dot
//!                     bottom-right  empty
//! inner row 0       sync ticks: alternating cell, full payload width
//! inner rows 1..2   32 header bits in the left 16 columns, rest reserved 0
//! inner rows 3..    payload symbol cells
//! ```

use nayr_profiles::StaticProfile;

/// Border + gap rings around the payload area.
pub const EDGE: u16 = 3;
/// Sync row plus the two header-bit rows.
pub const HEADER_ROWS: u16 = 3;
/// White margin around the code area when rendering (not part of the frame).
pub const QUIET_CELLS: u16 = 2;
/// Number of bits carried by the visual header.
pub const HEADER_BITS: usize = 32;

/// Offsets of the 16 constellation points, in cell units, ordered as
/// `index = 4*iy + ix`. The value carried by a cell is the point index.
pub const CONSTELLATION: [(f64, f64); 16] = [
    (-0.30, -0.30), (-0.10, -0.30), (0.10, -0.30), (0.30, -0.30),
    (-0.30, -0.10), (-0.10, -0.10), (0.10, -0.10), (0.30, -0.10),
    (-0.30, 0.10), (-0.10, 0.10), (0.10, 0.10), (0.30, 0.10),
    (-0.30, 0.30), (-0.10, 0.30), (0.10, 0.30), (0.30, 0.30),
];
pub const RADIUS_SMALL: f64 = 0.090;
pub const RADIUS_LARGE: f64 = 0.140;
pub const BITS_PER_CELL: u8 = 5;
/// Value of the radius bit that selects the large dot.
pub const RADIUS_BIT_SHIFT: u8 = 4;

#[derive(Debug, Clone, Copy)]
pub struct Layout {
    pub profile: StaticProfile,
}

impl Layout {
    pub fn new(profile: StaticProfile) -> Self {
        Layout { profile }
    }

    /// Code area width in cells.
    pub fn width(&self) -> u16 {
        self.profile.cols + 2 * EDGE
    }

    /// Code area height in cells (equal to `width`).
    pub fn height(&self) -> u16 {
        self.profile.rows + HEADER_ROWS + 2 * EDGE
    }

    /// Total canvas size in cells including the white quiet zone.
    pub fn canvas_cells(&self) -> u16 {
        self.width() + 2 * QUIET_CELLS
    }

    /// Top-left corner of the payload area in cell units.
    pub fn payload_origin(&self) -> (f64, f64) {
        (EDGE as f64, (EDGE + HEADER_ROWS) as f64)
    }

    /// Centre of payload cell (row, col) in cell units.
    pub fn payload_cell_center(&self, row: u16, col: u16) -> (f64, f64) {
        let (ox, oy) = self.payload_origin();
        (ox + col as f64 + 0.5, oy + row as f64 + 0.5)
    }

    /// Cell index (row-major over the payload grid) for a payload coordinate.
    pub fn payload_index(&self, row: u16, col: u16) -> usize {
        row as usize * self.profile.cols as usize + col as usize
    }

    /// Cell (row, col) for a payload index.
    pub fn payload_coords(&self, index: usize) -> (u16, u16) {
        let cols = self.profile.cols as usize;
        ((index / cols) as u16, (index % cols) as u16)
    }

    /// Cell coordinates of header bit `b` (0..32) inside the code area.
    pub fn header_bit_cell(&self, b: usize) -> (u16, u16) {
        debug_assert!(b < HEADER_BITS);
        let col = (b % 16) as u16;
        let row = 1 + (b / 16) as u16;
        (EDGE + col, EDGE + row)
    }

    /// True when the sync row has a dark cell at payload column `c`.
    pub fn sync_dark(&self, c: u16) -> bool {
        c % 2 == 0
    }

    /// Orientation markers: (x, y, size) in cell units.
    pub fn markers(&self) -> [(u16, u16, u16); 4] {
        let w = self.width();
        let h = self.height();
        [(1, 1, 2), (w - 2, 1, 1), (1, h - 2, 1), (w - 2, h - 2, 0)]
    }

    /// Centre and radius of the dot drawn for `symbol` (0..32) in cell (row, col).
    pub fn dot(&self, row: u16, col: u16, symbol: u8) -> (f64, f64, f64) {
        let (cx, cy) = self.payload_cell_center(row, col);
        let point = (symbol & 0x0F) as usize;
        let (dx, dy) = CONSTELLATION[point];
        let radius = if symbol & (1 << RADIUS_BIT_SHIFT) != 0 { RADIUS_LARGE } else { RADIUS_SMALL };
        (cx + dx, cy + dy, radius)
    }

    /// Map a logical cell coordinate to canvas cell coordinates for one of the
    /// four rotation hypotheses (0 = upright).
    pub fn rotate_cell(&self, x: f64, y: f64, rotation: u8) -> (f64, f64) {
        let w = self.width() as f64;
        match rotation & 3 {
            0 => (x, y),
            1 => (w - y, x),
            2 => (w - x, w - y),
            _ => (y, w - x),
        }
    }

    /// Inverse of [`Layout::rotate_cell`].
    pub fn unrotate_cell(&self, x: f64, y: f64, rotation: u8) -> (f64, f64) {
        let w = self.width() as f64;
        match rotation & 3 {
            0 => (x, y),
            1 => (y, w - x),
            2 => (w - x, w - y),
            _ => (w - y, x),
        }
    }
}

/// Deterministic cell permutation: bit group `k` (5 bits) is carried by cell
/// `order[k]`. Spreading the payload across the grid with a fixed pseudo-random
/// permutation turns a local blot (finger, glare, tear) into scattered single
/// byte errors that Reed-Solomon can repair, instead of one burst that wipes a
/// whole block.
#[derive(Debug, Clone)]
pub struct SymbolOrder {
    pub order: Vec<usize>,
}

impl SymbolOrder {
    pub fn new(profile: StaticProfile) -> Self {
        let n = profile.cells();
        let mut order: Vec<usize> = (0..n).collect();
        let mut state = profile.interleave_seed | 1;
        let mut next = || {
            // xorshift64*
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            state.wrapping_mul(0x2545_F491_4F6C_DD1D)
        };
        for i in (1..n).rev() {
            let j = (next() % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        SymbolOrder { order }
    }

    /// Bytes -> one symbol per payload cell (indexed by cell index).
    pub fn bytes_to_symbols(&self, payload: &[u8], bits_per_cell: u8) -> Vec<u8> {
        let cells = self.order.len();
        let mut symbols = vec![0u8; cells];
        let mut bit_pos = 0usize;
        for k in 0..cells {
            let mut v = 0u8;
            for b in 0..bits_per_cell as usize {
                let byte = payload[bit_pos / 8];
                let bit = (byte >> (7 - (bit_pos % 8))) & 1;
                v = (v << 1) | bit;
                bit_pos += 1;
            }
            symbols[self.order[k]] = v;
        }
        symbols
    }

    /// One symbol per payload cell -> bytes (inverse of `bytes_to_symbols`).
    pub fn symbols_to_bytes(&self, symbols: &[u8], bits_per_cell: u8) -> Vec<u8> {
        let cells = self.order.len();
        let mut out = vec![0u8; cells * bits_per_cell as usize / 8];
        let mut bit_pos = 0usize;
        for k in 0..cells {
            let v = symbols[self.order[k]];
            for b in (0..bits_per_cell as usize).rev() {
                let bit = (v >> b) & 1;
                if bit != 0 {
                    out[bit_pos / 8] |= 1 << (7 - (bit_pos % 8));
                }
                bit_pos += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nayr_profiles::NVGF_STATIC_1;

    #[test]
    fn code_area_is_square() {
        let l = Layout::new(NVGF_STATIC_1);
        assert_eq!(l.width(), l.height());
        assert_eq!(l.width(), 32 + 6);
        assert_eq!(l.canvas_cells(), 38 + 4);
    }

    #[test]
    fn header_bits_fit_inside_the_band() {
        let l = Layout::new(NVGF_STATIC_1);
        for b in 0..HEADER_BITS {
            let (x, y) = l.header_bit_cell(b);
            assert!(x >= EDGE && x < EDGE + 16, "bit {} x {}", b, x);
            assert!(y >= EDGE + 1 && y < EDGE + HEADER_ROWS, "bit {} y {}", b, y);
        }
    }

    #[test]
    fn payload_cells_stay_inside_code_area() {
        let l = Layout::new(NVGF_STATIC_1);
        let (x0, y0) = l.payload_origin();
        let last = l.payload_cell_center(NVGF_STATIC_1.rows - 1, NVGF_STATIC_1.cols - 1);
        assert!(last.0 < x0 + NVGF_STATIC_1.cols as f64);
        assert!(last.1 < y0 + NVGF_STATIC_1.rows as f64);
        assert_eq!(l.width(), (x0 + NVGF_STATIC_1.cols as f64) as u16 + EDGE);
    }

    #[test]
    fn dot_stays_inside_its_cell() {
        let l = Layout::new(NVGF_STATIC_1);
        for symbol in 0..32u8 {
            let (x, y, r) = l.dot(5, 7, symbol);
            let (cx, cy) = l.payload_cell_center(5, 7);
            assert!((x - cx).abs() + r < 0.5, "symbol {} escapes the cell in x", symbol);
            assert!((y - cy).abs() + r < 0.5, "symbol {} escapes the cell in y", symbol);
        }
    }

    #[test]
    fn rotation_transforms_are_inverses() {
        let l = Layout::new(NVGF_STATIC_1);
        for k in 0..4u8 {
            for (x, y) in [(3.0, 4.0), (10.5, 20.25), (37.0, 1.0)] {
                let (rx, ry) = l.rotate_cell(x, y, k);
                let (bx, by) = l.unrotate_cell(rx, ry, k);
                assert!((bx - x).abs() < 1e-9 && (by - y).abs() < 1e-9, "rot {}", k);
            }
        }
    }

    #[test]
    fn symbol_order_is_a_permutation_and_roundtrips() {
        let p = NVGF_STATIC_1;
        let order = SymbolOrder::new(p);
        let mut seen = vec![false; p.cells()];
        for &c in &order.order {
            assert!(!seen[c], "duplicate cell in permutation");
            seen[c] = true;
        }
        assert!(seen.iter().all(|&s| s));
        assert_eq!(SymbolOrder::new(p).order, order.order, "permutation must be deterministic");

        let payload: Vec<u8> = (0..p.payload_bytes()).map(|i| (i * 97 % 256) as u8).collect();
        let symbols = order.bytes_to_symbols(&payload, BITS_PER_CELL);
        assert_eq!(symbols.len(), p.cells());
        let back = order.symbols_to_bytes(&symbols, BITS_PER_CELL);
        assert_eq!(back, payload);
    }

    #[test]
    fn permutation_spreads_adjacent_cells() {
        // Neighbouring cells must not carry neighbouring bit groups, otherwise a
        // blot would wipe a contiguous run of bytes.
        let order = SymbolOrder::new(NVGF_STATIC_1);
        let mut inverse = vec![0usize; order.order.len()];
        for (k, &c) in order.order.iter().enumerate() {
            inverse[c] = k;
        }
        let cols = NVGF_STATIC_1.cols as usize;
        let mut adjacent = 0;
        for r in 0..NVGF_STATIC_1.rows as usize {
            for c in 0..NVGF_STATIC_1.cols as usize - 1 {
                let a = inverse[r * cols + c];
                let b = inverse[r * cols + c + 1];
                if b == a + 1 || a == b + 1 {
                    adjacent += 1;
                }
            }
        }
        let total = NVGF_STATIC_1.rows as usize * (NVGF_STATIC_1.cols as usize - 1);
        assert!(adjacent * 4 < total, "permutation leaves {} of {} neighbours adjacent", adjacent, total);
    }
}
