//! # NAYR Vision Engine
//!
//! Reads images, finds a NAYR frame, corrects perspective and hands the
//! rectified cell grid to the decoder. It also carries the degradation models
//! the optical test suite uses to reproduce lighting, distance, rotation,
//! blur, noise and occlusion conditions (spec §6.6, §16.3).

pub mod degrade;
pub mod inflate;
pub mod ops;
pub mod pngread;

pub use ops::{bilinear, detect_frame, label_dark_components, otsu_threshold, rect_darkness, rectify, Detection, Quad};
pub use pngread::read_png;
