//! # NAYR Core Engine
//!
//! Owns the pieces every other NAYR engine depends on: the unified error
//! model, resource limits, protocol/implementation versioning, process-wide
//! configuration and the capability report.
//!
//! NAYR is an independent optical communication system: its data model, wire
//! protocol (`NAYR/1`), visual geometry framework (`NVGF`), encoder, decoder,
//! vision and recovery engines are implemented in this repository. Third-party
//! crates are not used for any of the core logic (spec §2, §3).

pub mod context;
pub mod error;
pub mod limits;
pub mod version;

pub use context::{
    capabilities, clear_last_error, config, get_last_error, initialize, is_initialized, set_last_error,
    shutdown, Capabilities, CoreConfig,
};
pub use error::{err, ErrorCode, NayrError, NayrResult};
pub use limits::Limits;
pub use version::{ProtocolVersion, IMPL_VERSION, PROTOCOL_NAME, SUPPORTED_MAJOR, SUPPORTED_MINOR};
