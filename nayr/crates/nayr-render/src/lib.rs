//! # NAYR Rendering Engine
//!
//! Turns the geometry engine's cell layout into a real image, and serialises
//! that image as PNG. It draws nothing the geometry did not define, and it
//! refuses frames that do not fit the profile instead of truncating them
//! (spec §6.5).

pub mod canvas;
pub mod png;
pub mod renderer;

pub use canvas::{Canvas, BLACK, WHITE};
pub use png::{adler32, crc32_ieee, encode_gray};
pub use renderer::{
    container_bytes, ecc_id, header_bits_value, radius_bit_shift, render_static, render_static_png,
    symbol_bits, RenderOptions, Rendered,
};
