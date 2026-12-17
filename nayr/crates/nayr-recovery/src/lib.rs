//! # NAYR Recovery Engine
//!
//! Byte-level forward error correction for the optical channel. NAYR does not
//! invent a correction code: Reed-Solomon over GF(256) is used with parameters
//! that are fixed per NVGF profile and documented (spec §6.8).

pub mod gf256;
pub mod rs;

pub use gf256::Gf256;
pub use rs::{decode_blocks, encode_blocks, DecodeReport, ReedSolomon};
