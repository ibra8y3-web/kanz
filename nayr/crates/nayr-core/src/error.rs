//! NAYR unified error model.
//!
//! Every engine returns [`NayrError`] carrying a stable numeric [`ErrorCode`].
//! Codes are grouped by layer so a caller can classify a failure without
//! parsing messages:
//!   1xxx core/configuration   2xxx wire protocol   3xxx data model
//!   4xxx optical/vision       5xxx recovery        9xxx not implemented
//!
//! Codes are part of the public contract: they must never be renumbered.
//! See protocol/error-codes.md.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum ErrorCode {
    Ok = 0,

    // ---- 1xxx: core, configuration, versioning -------------------------
    NotInitialized = 1000,
    AlreadyInitialized = 1001,
    InvalidConfig = 1002,
    UnsupportedVersion = 1003,
    UnsupportedProfile = 1004,
    LimitExceeded = 1005,
    InvalidArgument = 1006,

    // ---- 2xxx: wire protocol ------------------------------------------
    BadMagic = 2000,
    BadHeaderLength = 2001,
    BadReservedField = 2002,
    HeaderCrcMismatch = 2003,
    FrameCrcMismatch = 2004,
    InvalidFrameCount = 2005,
    FrameIndexOutOfRange = 2006,
    FragmentLengthMismatch = 2007,
    MessageTooLarge = 2008,
    SessionMismatch = 2009,
    SequenceMismatch = 2010,
    MissingFrames = 2011,
    TruncatedFrame = 2012,
    UnknownMessageType = 2013,
    InvalidTotalLength = 2014,
    MessageTypeMismatch = 2015,

    // ---- 3xxx: data model / content -----------------------------------
    InvalidContentModel = 3000,
    CborError = 3001,
    HashMismatch = 3002,
    UnsupportedCompression = 3003,
    ContentLengthMismatch = 3004,
    UnsupportedContentType = 3005,

    // ---- 4xxx: optical / vision ---------------------------------------
    FrameNotFound = 4000,
    LowConfidence = 4001,
    SymbolError = 4003,
    ImageTooSmall = 4004,
    ProfileMismatch = 4005,
    UnsupportedImageFormat = 4006,
    OrientationUndetermined = 4007,
    PayloadRegionInvalid = 4008,
    ImageTooLarge = 4009,

    // ---- 5xxx: recovery ------------------------------------------------
    EccUncorrectable = 5000,
    EccInvalidParameters = 5001,

    // ---- 9xxx: declared but not implemented in this build -------------
    NotImplemented = 9000,
}

impl ErrorCode {
    pub fn code(self) -> u16 {
        self as u16
    }

    /// Stable symbolic name, used in reports, JSON output and test vectors.
    pub fn name(self) -> &'static str {
        use ErrorCode::*;
        match self {
            Ok => "OK",
            NotInitialized => "NOT_INITIALIZED",
            AlreadyInitialized => "ALREADY_INITIALIZED",
            InvalidConfig => "INVALID_CONFIG",
            UnsupportedVersion => "UNSUPPORTED_VERSION",
            UnsupportedProfile => "UNSUPPORTED_PROFILE",
            LimitExceeded => "LIMIT_EXCEEDED",
            InvalidArgument => "INVALID_ARGUMENT",
            BadMagic => "BAD_MAGIC",
            BadHeaderLength => "BAD_HEADER_LENGTH",
            BadReservedField => "BAD_RESERVED_FIELD",
            HeaderCrcMismatch => "HEADER_CRC_MISMATCH",
            FrameCrcMismatch => "FRAME_CRC_MISMATCH",
            InvalidFrameCount => "INVALID_FRAME_COUNT",
            FrameIndexOutOfRange => "FRAME_INDEX_OUT_OF_RANGE",
            FragmentLengthMismatch => "FRAGMENT_LENGTH_MISMATCH",
            MessageTooLarge => "MESSAGE_TOO_LARGE",
            SessionMismatch => "SESSION_MISMATCH",
            SequenceMismatch => "SEQUENCE_MISMATCH",
            MissingFrames => "MISSING_FRAMES",
            TruncatedFrame => "TRUNCATED_FRAME",
            UnknownMessageType => "UNKNOWN_MESSAGE_TYPE",
            InvalidTotalLength => "INVALID_TOTAL_LENGTH",
            MessageTypeMismatch => "MESSAGE_TYPE_MISMATCH",
            InvalidContentModel => "INVALID_CONTENT_MODEL",
            CborError => "CBOR_ERROR",
            HashMismatch => "HASH_MISMATCH",
            UnsupportedCompression => "UNSUPPORTED_COMPRESSION",
            ContentLengthMismatch => "CONTENT_LENGTH_MISMATCH",
            UnsupportedContentType => "UNSUPPORTED_CONTENT_TYPE",
            FrameNotFound => "FRAME_NOT_FOUND",
            LowConfidence => "LOW_CONFIDENCE",
            SymbolError => "SYMBOL_ERROR",
            ImageTooSmall => "IMAGE_TOO_SMALL",
            ProfileMismatch => "PROFILE_MISMATCH",
            UnsupportedImageFormat => "UNSUPPORTED_IMAGE_FORMAT",
            OrientationUndetermined => "ORIENTATION_UNDETERMINED",
            PayloadRegionInvalid => "PAYLOAD_REGION_INVALID",
            ImageTooLarge => "IMAGE_TOO_LARGE",
            EccUncorrectable => "ECC_UNCORRECTABLE",
            EccInvalidParameters => "ECC_INVALID_PARAMETERS",
            NotImplemented => "NOT_IMPLEMENTED",
        }
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.name(), self.code())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NayrError {
    pub code: ErrorCode,
    pub message: String,
}

impl NayrError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        NayrError { code, message: message.into() }
    }

    pub fn with_code(code: ErrorCode) -> Self {
        NayrError { code, message: code.name().to_string() }
    }
}

impl fmt::Display for NayrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for NayrError {}

pub type NayrResult<T> = Result<T, NayrError>;

/// Convenience constructor used across the engines.
pub fn err<T>(code: ErrorCode, message: impl Into<String>) -> NayrResult<T> {
    Err(NayrError::new(code, message))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_unique() {
        let all = [
            ErrorCode::Ok,
            ErrorCode::NotInitialized,
            ErrorCode::AlreadyInitialized,
            ErrorCode::InvalidConfig,
            ErrorCode::UnsupportedVersion,
            ErrorCode::UnsupportedProfile,
            ErrorCode::LimitExceeded,
            ErrorCode::InvalidArgument,
            ErrorCode::BadMagic,
            ErrorCode::BadHeaderLength,
            ErrorCode::BadReservedField,
            ErrorCode::HeaderCrcMismatch,
            ErrorCode::FrameCrcMismatch,
            ErrorCode::InvalidFrameCount,
            ErrorCode::FrameIndexOutOfRange,
            ErrorCode::FragmentLengthMismatch,
            ErrorCode::MessageTooLarge,
            ErrorCode::SessionMismatch,
            ErrorCode::SequenceMismatch,
            ErrorCode::MissingFrames,
            ErrorCode::TruncatedFrame,
            ErrorCode::UnknownMessageType,
            ErrorCode::InvalidTotalLength,
            ErrorCode::MessageTypeMismatch,
            ErrorCode::InvalidContentModel,
            ErrorCode::CborError,
            ErrorCode::HashMismatch,
            ErrorCode::UnsupportedCompression,
            ErrorCode::ContentLengthMismatch,
            ErrorCode::UnsupportedContentType,
            ErrorCode::FrameNotFound,
            ErrorCode::LowConfidence,
            ErrorCode::SymbolError,
            ErrorCode::ImageTooSmall,
            ErrorCode::ProfileMismatch,
            ErrorCode::UnsupportedImageFormat,
            ErrorCode::OrientationUndetermined,
            ErrorCode::PayloadRegionInvalid,
            ErrorCode::ImageTooLarge,
            ErrorCode::EccUncorrectable,
            ErrorCode::EccInvalidParameters,
            ErrorCode::NotImplemented,
        ];
        let mut codes: Vec<u16> = all.iter().map(|c| c.code()).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), all.len(), "duplicate error codes");
        for c in all {
            assert_eq!(c.code() as usize / 1000 >= 1 || c.code() == 0, true);
            assert!(!c.name().is_empty());
        }
    }

    #[test]
    fn display_includes_name_and_code() {
        let e = NayrError::new(ErrorCode::BadMagic, "magic mismatch");
        let s = format!("{}", e);
        assert!(s.contains("BAD_MAGIC"));
        assert!(s.contains("2000"));
    }
}
