//! Protocol and implementation versioning (spec §18).
//!
//! Rules:
//!  * a major bump means the wire format changed incompatibly;
//!  * a minor bump adds compatible features only;
//!  * an unknown major version is rejected, never guessed at.

use crate::error::{err, ErrorCode, NayrResult};
use std::fmt;

pub const PROTOCOL_NAME: &str = "NAYR/1";
pub const SUPPORTED_MAJOR: u8 = 1;
pub const SUPPORTED_MINOR: u8 = 0;
/// Version of this implementation (`nayr-core` crate version).
pub const IMPL_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProtocolVersion {
    pub major: u8,
    pub minor: u8,
}

impl ProtocolVersion {
    pub const fn new(major: u8, minor: u8) -> Self {
        ProtocolVersion { major, minor }
    }

    pub const fn current() -> Self {
        ProtocolVersion { major: SUPPORTED_MAJOR, minor: SUPPORTED_MINOR }
    }

    /// A peer speaking the same major version is compatible; its minor may be
    /// higher than ours (features we ignore are additive by rule).
    pub fn is_supported(self) -> bool {
        self.major == SUPPORTED_MAJOR
    }

    pub fn check(self) -> NayrResult<()> {
        if self.is_supported() {
            Ok(())
        } else {
            err(
                ErrorCode::UnsupportedVersion,
                format!("unsupported protocol major version {} (supported: {})", self.major, SUPPORTED_MAJOR),
            )
        }
    }
}

impl fmt::Display for ProtocolVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_is_supported() {
        ProtocolVersion::current().check().unwrap();
        assert!(ProtocolVersion::new(1, 7).is_supported());
        assert!(!ProtocolVersion::new(2, 0).is_supported());
        assert_eq!(
            ProtocolVersion::new(2, 0).check().unwrap_err().code,
            ErrorCode::UnsupportedVersion
        );
    }
}
