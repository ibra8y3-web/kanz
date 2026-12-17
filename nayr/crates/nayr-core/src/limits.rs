//! Resource limits.
//!
//! Every limit here exists for a stated reason (spec §17). Limits are
//! adjustable through [`crate::context::CoreConfig`]; they are never unbounded,
//! because the decoder is fed attacker-controlled images and frames.

use crate::error::{err, ErrorCode, NayrResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Largest logical message (content model bytes) accepted for encoding or
    /// delivered after decoding. 1 MiB: a static optical frame carries ~0.5 KiB,
    /// so this only bounds multi-frame messages; it stops a hostile header from
    /// requesting a huge allocation.
    pub max_message_bytes: usize,
    /// Largest Frame Count accepted. 4096 frames at 0.5 KiB each is ~2 MiB,
    /// which already exceeds `max_message_bytes` for any sane profile.
    pub max_frames: u16,
    /// Largest single fragment (frame body) accepted. 64 KiB matches the
    /// u16-friendly transport window and keeps one frame within L2 cache.
    pub max_fragment_bytes: usize,
    /// Largest image dimension (width or height) the vision engine will load.
    /// 4096 px: above every current phone camera still capture we decode, and
    /// caps a hostile image at 4096*4096 bytes of grayscale.
    pub max_image_dim: u32,
    /// Wall-clock budget for one frame decode, in milliseconds. Reported and
    /// enforced cooperatively by long loops (symbol sampling).
    pub max_decode_ms: u64,
    /// Largest number of optical symbol cells a profile may declare.
    pub max_symbol_cells: usize,
    /// Maximum nesting depth accepted by the CBOR reader.
    pub max_cbor_depth: u8,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_message_bytes: 1 << 20,
            max_frames: 4096,
            max_fragment_bytes: 64 * 1024,
            max_image_dim: 4096,
            max_decode_ms: 5000,
            max_symbol_cells: 4096,
            max_cbor_depth: 8,
        }
    }
}

impl Limits {
    pub fn validate(&self) -> NayrResult<()> {
        if self.max_message_bytes == 0 || self.max_message_bytes > (1 << 26) {
            return err(ErrorCode::InvalidConfig, "max_message_bytes out of range 1..=64MiB");
        }
        if self.max_frames == 0 {
            return err(ErrorCode::InvalidConfig, "max_frames must be > 0");
        }
        if self.max_fragment_bytes == 0 || self.max_fragment_bytes > (1 << 20) {
            return err(ErrorCode::InvalidConfig, "max_fragment_bytes out of range 1..=1MiB");
        }
        if self.max_image_dim < 64 || self.max_image_dim > 16384 {
            return err(ErrorCode::InvalidConfig, "max_image_dim out of range 64..=16384");
        }
        if self.max_decode_ms == 0 {
            return err(ErrorCode::InvalidConfig, "max_decode_ms must be > 0");
        }
        if self.max_symbol_cells == 0 || self.max_symbol_cells > (1 << 20) {
            return err(ErrorCode::InvalidConfig, "max_symbol_cells out of range 1..=1M");
        }
        if self.max_cbor_depth == 0 || self.max_cbor_depth > 32 {
            return err(ErrorCode::InvalidConfig, "max_cbor_depth out of range 1..=32");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        Limits::default().validate().unwrap();
    }

    #[test]
    fn zero_limits_rejected() {
        let mut l = Limits::default();
        l.max_frames = 0;
        assert_eq!(l.validate().unwrap_err().code, ErrorCode::InvalidConfig);
        let mut l = Limits::default();
        l.max_message_bytes = 0;
        assert!(l.validate().is_err());
        let mut l = Limits::default();
        l.max_image_dim = 8;
        assert!(l.validate().is_err());
    }
}
