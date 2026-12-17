//! Phase A research: three candidate visual encodings, built as working
//! prototypes, plus the harness that measures them. Nothing here ships in the
//! SDK; it exists so the NVGF design choice is backed by measurements instead of
//! opinion (spec §4.1, §4.2).

pub mod design_a;
pub mod design_b;
pub mod design_c;
pub mod frame;
pub mod harness;
pub mod wire;

pub const CANONICAL_PPC: u32 = harness::CANONICAL_PPC;
