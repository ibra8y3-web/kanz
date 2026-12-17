//! # NAYR/1 wire protocol
//!
//! Binary, self-describing, big-endian frame format with a 48-byte header, a
//! body, and a trailing CRC32C. The protocol is independent of any visual
//! representation: NVGF turns these bytes into an image (spec §7).

pub mod assemble;
pub mod crc32c;
pub mod frame;
pub mod header;
pub mod types;

pub use assemble::{AcceptOutcome, Message, MessageAssembler};
pub use crc32c::{crc32c, Crc32c};
pub use frame::Frame;
pub use header::{FrameHeader, HEADER_LEN, MAGIC, MIN_FRAME_LEN, TRAILER_LEN};
pub use types::{flags, unsupported_feature, validate_flags, MessageType};
