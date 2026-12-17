//! # NAYR Geometry Engine
//!
//! Owns the NVGF static layout: where the border, orientation markers, sync
//! ticks, visual header and payload cells sit, how a 5-bit symbol becomes a dot
//! position and radius, and how payload bytes map onto cells (spec §6.4).

pub mod homography;
pub mod layout;

pub use homography::Homography;
pub use layout::{
    Layout, SymbolOrder, BITS_PER_CELL, CONSTELLATION, EDGE, HEADER_BITS, HEADER_ROWS, QUIET_CELLS,
    RADIUS_BIT_SHIFT, RADIUS_LARGE, RADIUS_SMALL,
};
