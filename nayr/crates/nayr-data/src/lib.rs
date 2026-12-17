//! # NAYR Data Engine
//!
//! Owns the content model, its deterministic CBOR encoding (RFC 8949 subset)
//! and the SHA-256 integrity check. It never compresses or encrypts: those are
//! separate stages that rewrite the payload and are recorded as fields, so
//! original bytes stay distinguishable from transformed ones (spec §6.2).

pub mod cbor;
pub mod model;
pub mod sha256;

pub use model::{ContentModel, ContentPreview, ContentType, CONTENT_MODEL_VERSION};
pub use sha256::{hex, sha256, Sha256};
