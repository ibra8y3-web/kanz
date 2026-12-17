//! NVGF profile registry.
//!
//! A profile fixes everything the optical layer needs to agree on: grid size,
//! bits per cell, error-correction parameters, interleaving seed and the
//! minimum render size. The wire protocol does not change between profiles
//! (spec §5.2).
//!
//! Only profiles that are actually implemented and tested are listed in
//! [`all`]. Anything else is a design note in `visual-spec/profiles/`, not a
//! capability.

use nayr_core::{err, ErrorCode, NayrResult};

/// Magic that opens the NVGF optical container inside the payload region.
pub const CONTAINER_MAGIC: [u8; 4] = *b"NVG1";
/// Container header: magic (4) + profile id (1) + container version (1) +
/// NAYR frame length (2, big-endian).
pub const CONTAINER_HEADER_LEN: usize = 8;
pub const CONTAINER_VERSION: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaticProfile {
    /// Stable numeric profile id used in the visual header and container.
    pub id: u8,
    pub version: u8,
    pub name: &'static str,
    /// Payload columns.
    pub cols: u16,
    /// Payload rows. The code area is square because
    /// `rows = cols - HEADER_ROWS` (see nayr_geometry::HEADER_ROWS).
    pub rows: u16,
    pub bits_per_cell: u8,
    /// Number of Reed-Solomon blocks the payload byte area is split into.
    pub rs_blocks: u16,
    /// Parity bytes per block (must be even).
    pub rs_parity: u16,
    /// Seed of the deterministic cell permutation that spreads damage.
    pub interleave_seed: u64,
    /// Smallest render width that keeps >= 6 px per cell.
    pub min_render_px: u32,
}

impl StaticProfile {
    pub fn cells(&self) -> usize {
        self.cols as usize * self.rows as usize
    }

    pub fn payload_bits(&self) -> usize {
        self.cells() * self.bits_per_cell as usize
    }

    /// Bytes actually carried by the symbol area (data + parity).
    pub fn payload_bytes(&self) -> usize {
        self.payload_bits() / 8
    }

    pub fn parity_bytes(&self) -> usize {
        self.rs_blocks as usize * self.rs_parity as usize
    }

    /// Bytes available for the NVGF container (container header + NAYR frame).
    pub fn data_bytes(&self) -> usize {
        self.payload_bytes() - self.parity_bytes()
    }

    /// Largest NAYR frame (header + body + CRC) one static frame can carry.
    pub fn frame_capacity(&self) -> usize {
        self.data_bytes() - CONTAINER_HEADER_LEN
    }

    pub fn data_per_block(&self) -> usize {
        self.data_bytes() / self.rs_blocks as usize
    }

    pub fn block_len(&self) -> usize {
        self.data_per_block() + self.rs_parity as usize
    }

    pub fn validate(&self) -> NayrResult<()> {
        if self.cols < 8 || self.rows < 8 || self.cols > 128 || self.rows > 128 {
            return err(ErrorCode::InvalidConfig, "payload grid out of supported range 8..=128");
        }
        if self.bits_per_cell == 0 || self.bits_per_cell > 8 {
            return err(ErrorCode::InvalidConfig, "bits_per_cell must be 1..=8");
        }
        if self.payload_bits() % 8 != 0 {
            return err(
                ErrorCode::InvalidConfig,
                format!("payload bits {} is not a whole number of bytes", self.payload_bits()),
            );
        }
        if self.rs_blocks == 0 {
            return err(ErrorCode::InvalidConfig, "rs_blocks must be > 0");
        }
        if self.rs_parity == 0 || self.rs_parity % 2 != 0 {
            return err(ErrorCode::InvalidConfig, "rs_parity must be even and > 0");
        }
        if self.data_bytes() % self.rs_blocks as usize != 0 {
            return err(
                ErrorCode::InvalidConfig,
                format!("data area {} does not divide into {} blocks", self.data_bytes(), self.rs_blocks),
            );
        }
        if self.block_len() > 255 {
            return err(
                ErrorCode::InvalidConfig,
                format!("RS block length {} exceeds the GF(256) maximum of 255", self.block_len()),
            );
        }
        if self.frame_capacity() < 64 {
            return err(ErrorCode::InvalidConfig, "frame capacity below 64 bytes is not usable");
        }
        Ok(())
    }
}

/// NVGF-STATIC-1: the profile implemented and measured in phases A and C.
/// Grid 32 x 29 payload cells (square code area of 36 x 36 cells), 5 bits per
/// cell, Reed-Solomon (145,123) x 4 blocks.
pub const NVGF_STATIC_1: StaticProfile = StaticProfile {
    id: 1,
    version: 1,
    name: "NVGF-STATIC-1",
    cols: 32,
    rows: 29,
    bits_per_cell: 5,
    rs_blocks: 4,
    rs_parity: 22,
    interleave_seed: 0x4E41_5952_0000_0001,
    min_render_px: 512,
};

pub fn all() -> &'static [StaticProfile] {
    &[NVGF_STATIC_1]
}

pub fn by_id(id: u8, version: u8) -> Option<&'static StaticProfile> {
    all().iter().find(|p| p.id == id && p.version == version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_profile_is_self_consistent() {
        for p in all() {
            p.validate().unwrap_or_else(|e| panic!("{}: {}", p.name, e));
            assert_eq!(
                p.rows,
                p.cols - nayr_geometry_header_rows(),
                "code area must be square for orientation handling"
            );
        }
    }

    // duplicated here so nayr-profiles does not depend on nayr-geometry
    fn nayr_geometry_header_rows() -> u16 {
        3
    }

    #[test]
    fn capacities() {
        let p = NVGF_STATIC_1;
        assert_eq!(p.cells(), 32 * 29);
        assert_eq!(p.payload_bits(), 928 * 5);
        assert_eq!(p.payload_bytes(), 580);
        assert_eq!(p.parity_bytes(), 4 * 22);
        assert_eq!(p.data_bytes(), 580 - 88);
        assert_eq!(p.frame_capacity(), 580 - 88 - 8);
        assert_eq!(p.data_per_block(), 123);
        assert_eq!(p.block_len(), 145);
        assert!(p.frame_capacity() >= 64);
    }

    #[test]
    fn bad_profiles_rejected() {
        let mut p = NVGF_STATIC_1;
        p.rs_blocks = 0;
        assert!(p.validate().is_err());
        let mut p = NVGF_STATIC_1;
        p.rs_parity = 7;
        assert!(p.validate().is_err());
        let mut p = NVGF_STATIC_1;
        p.rs_blocks = 7;
        assert!(p.validate().is_err());
        let mut p = NVGF_STATIC_1;
        p.cols = 4;
        assert!(p.validate().is_err());
    }

    #[test]
    fn registry_lookup() {
        assert!(by_id(1, 1).is_some());
        assert!(by_id(1, 2).is_none());
        assert!(by_id(9, 1).is_none());
    }
}
