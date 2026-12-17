//! # NAYR SDK
//!
//! One entry point for applications: create content, encode it into a NAYR/1
//! frame, render it to an image, and go the other way from a photo back to
//! verified content. The function names follow spec §14.1.
//!
//! Functions for later phases exist and return `NOT_IMPLEMENTED` with the phase
//! that will deliver them. They never pretend to work (spec §2.6, §2.10).

use nayr_core::{err, Capabilities, CoreConfig, ErrorCode, Limits, NayrError, NayrResult, ProtocolVersion};
use nayr_data::{ContentModel, ContentPreview, ContentType};
use nayr_decoder::{decode_static, DecodedFrame, VisualHeader};
use nayr_profiles::{StaticProfile, NVGF_STATIC_1};
use nayr_render::{render_static, Canvas, RenderOptions};
use nayr_vision::Detection;
use nayr_wire::{Frame, FrameHeader, MessageType};

pub mod sequence;
pub mod session;

pub use sequence::{
    fragment_size_for, frame_overhead, nayr_decode_sequence, nayr_encode_sequence, nayr_recover,
    SequenceReader, SequenceResult,
};
pub use session::{
    nayr_session_accept, nayr_session_confirm, nayr_session_hello, nayr_session_verify_confirm,
    NayrSession,
};

pub struct Encoder {
    pub profile: StaticProfile,
    pub limits: Limits,
}

pub struct Decoder {
    pub profile: StaticProfile,
    pub limits: Limits,
}

#[derive(Debug, Clone)]
pub struct EncodedMessage {
    /// Complete NAYR/1 frame bytes (header + body + frame CRC).
    pub frame_bytes: Vec<u8>,
    pub content: ContentModel,
    pub profile: StaticProfile,
    pub session_id: [u8; 16],
    pub sequence: u32,
    pub capacity_bytes: usize,
}

#[derive(Debug, Clone)]
pub struct DecodedMessage {
    pub header: FrameHeader,
    pub content: ContentModel,
    pub preview: ContentPreview,
    pub visual: VisualHeader,
    pub corrected_bytes: usize,
    pub rotation: u8,
    pub mean_symbol_margin: f64,
    pub frame_confidence: f64,
}

pub fn nayr_initialize(config: CoreConfig) -> NayrResult<()> {
    nayr_core::initialize(config)
}

pub fn nayr_shutdown() -> NayrResult<()> {
    nayr_core::shutdown()
}

pub fn nayr_get_version() -> (&'static str, &'static str, ProtocolVersion) {
    (nayr_core::PROTOCOL_NAME, nayr_core::IMPL_VERSION, ProtocolVersion::current())
}

pub fn nayr_get_capabilities() -> Capabilities {
    nayr_core::capabilities()
}

pub fn nayr_get_last_error() -> Option<NayrError> {
    nayr_core::get_last_error()
}

pub fn nayr_create_encoder(profile: StaticProfile) -> NayrResult<Encoder> {
    profile.validate()?;
    Ok(Encoder { profile, limits: Limits::default() })
}

pub fn nayr_create_decoder(profile: StaticProfile) -> NayrResult<Decoder> {
    profile.validate()?;
    Ok(Decoder { profile, limits: Limits::default() })
}

/// Derive a session id from the system clock. Sessions exist in the protocol
/// from day one; interactive negotiation arrives in phase F.
pub fn new_session_id() -> [u8; 16] {
    // On wasm32-unknown-unknown the standard library has no clock and
    // `SystemTime::now()` panics, so the seed there is a counter mixed with the
    // address of the counter. On every other target the clock is mixed in too.
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let addr = &COUNTER as *const _ as u64;
    #[cfg(not(target_arch = "wasm32"))]
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x1234_5678);
    #[cfg(target_arch = "wasm32")]
    let nanos = 0u64;
    let mut state = (nanos ^ addr.rotate_left(17) ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1;
    let mut id = [0u8; 16];
    for chunk in id.chunks_mut(8) {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let v = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
        chunk.copy_from_slice(&v.to_be_bytes());
    }
    id
}

/// Build the NAYR/1 frame for a content model with an explicit session and
/// sequence (used by tests and by sequential transfer in phase D).
pub fn nayr_encode_frame(
    enc: &Encoder,
    content: &ContentModel,
    session_id: [u8; 16],
    sequence: u32,
) -> NayrResult<EncodedMessage> {
    let body = content.encode();
    if body.len() > enc.limits.max_message_bytes {
        return err(
            ErrorCode::MessageTooLarge,
            format!("content model is {} bytes, limit {}", body.len(), enc.limits.max_message_bytes),
        );
    }
    let total = body.len() as u32;
    let mut header = FrameHeader::new(MessageType::Data, session_id, sequence, 0, 1, 0, total);
    header.flags = nayr_wire::flags::FINAL;
    let frame_bytes = Frame::new(header, body).encode();
    if frame_bytes.len() > enc.profile.frame_capacity() {
        return err(
            ErrorCode::LimitExceeded,
            format!(
                "encoded frame is {} bytes but {} holds {} bytes; use a shorter payload or a denser profile",
                frame_bytes.len(),
                enc.profile.name,
                enc.profile.frame_capacity()
            ),
        );
    }
    Ok(EncodedMessage {
        frame_bytes,
        content: content.clone(),
        profile: enc.profile,
        session_id,
        sequence,
        capacity_bytes: enc.profile.frame_capacity(),
    })
}


/// Largest payload of the given content type that fits one frame of this
/// profile. Measured by encoding, not estimated, so the number a UI shows is
/// the number the encoder will accept.
pub fn nayr_max_payload(enc: &Encoder, content_type: ContentType) -> NayrResult<usize> {
    let cap = enc.profile.frame_capacity();
    let mut lo = 0usize;
    let mut hi = cap;
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let model = ContentModel::new(content_type, vec![b'x'; mid]);
        let frame_len = model.encode().len() + 48 + 4;
        if frame_len <= cap {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    Ok(lo)
}

/// `nayr_encode(payload, profile)`: content bytes -> encoded NAYR message.
pub fn nayr_encode(enc: &Encoder, content_type: ContentType, payload: &[u8]) -> NayrResult<EncodedMessage> {
    let model = ContentModel::new(content_type, payload.to_vec());
    nayr_encode_frame(enc, &model, new_session_id(), 1)
}

pub fn nayr_encode_text(enc: &Encoder, text: &str) -> NayrResult<EncodedMessage> {
    nayr_encode(enc, ContentType::Text, text.as_bytes())
}

/// Anything a NAYR symbol can carry: bytes, their declared content type, and an
/// optional label. Text, links, contact cards, tickets, JSON and small files all
/// arrive here; the engine never interprets the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payload {
    pub content_type: ContentType,
    pub label: Option<String>,
    pub data: Vec<u8>,
}

impl Payload {
    pub fn new(content_type: ContentType, data: Vec<u8>) -> Self {
        Payload { content_type, label: None, data }
    }

    pub fn text(data: impl Into<Vec<u8>>) -> Self {
        Payload::new(ContentType::Text, data.into())
    }

    pub fn uri(uri: &str) -> Self {
        Payload::new(ContentType::Uri, uri.as_bytes().to_vec())
    }

    pub fn vcard(card: &str) -> Self {
        Payload::new(ContentType::VCard, card.as_bytes().to_vec())
    }

    pub fn with_label(mut self, label: &str) -> Self {
        self.label = Some(label.to_string());
        self
    }

    /// UTF-8 text when the content type is textual, otherwise `None`.
    pub fn as_text(&self) -> Option<String> {
        match self.content_type {
            ContentType::Text | ContentType::Uri | ContentType::VCard | ContentType::Json | ContentType::Ticket => {
                String::from_utf8(self.data.clone()).ok()
            }
            _ => None,
        }
    }
}

/// The one-symbol path: payload -> one frame. This is the call an integrating
/// application makes.
pub fn nayr_encode_payload(enc: &Encoder, payload: &Payload) -> NayrResult<EncodedMessage> {
    let mut model = ContentModel::new(payload.content_type, payload.data.clone());
    if let Some(label) = &payload.label {
        model = model.with_label(label.clone());
    }
    nayr_encode_frame(enc, &model, new_session_id(), 1)
}

/// The sequence path: payload -> as many frames as it needs.
pub fn nayr_encode_payload_sequence(
    enc: &Encoder,
    payload: &Payload,
    session_id: [u8; 16],
    sequence: u32,
) -> NayrResult<Vec<EncodedMessage>> {
    let mut model = ContentModel::new(payload.content_type, payload.data.clone());
    if let Some(label) = &payload.label {
        model = model.with_label(label.clone());
    }
    nayr_encode_sequence(enc, &model, session_id, sequence, None)
}

/// One frame -> payload. Verifies the frame CRC and the content hash.
pub fn nayr_decode_payload(frame_bytes: &[u8]) -> NayrResult<Payload> {
    let limits = Limits::default();
    let frame = Frame::parse(frame_bytes, &limits)?;
    let model = ContentModel::decode(&frame.body, &limits)?;
    Ok(Payload {
        content_type: model.content_type,
        label: model.label.and_then(|l| String::from_utf8(l).ok()),
        data: model.payload,
    })
}

/// Largest payload of a given content type that fits one symbol of this profile.
pub fn nayr_max_payload_for(enc: &Encoder, content_type: ContentType) -> NayrResult<usize> {
    nayr_max_payload(enc, content_type)
}

/// `nayr_render(encoded, geometry_profile)`: encoded message -> image.
pub fn nayr_render(enc: &Encoder, msg: &EncodedMessage, target_width_px: u32) -> NayrResult<Canvas> {
    let r = render_static(enc.profile, &msg.frame_bytes, RenderOptions { target_width_px })?;
    Ok(r.canvas)
}

pub fn nayr_render_png(enc: &Encoder, msg: &EncodedMessage, target_width_px: u32) -> NayrResult<Vec<u8>> {
    let canvas = nayr_render(enc, msg, target_width_px)?;
    Ok(nayr_render::encode_gray(canvas.width, canvas.height, &canvas.px))
}

impl DecodedMessage {
    /// Number of bytes the error-correction layer had to repair. Zero on a
    /// clean image; a large number is a warning about capture quality.
    pub fn correction_summary(&self) -> usize {
        self.corrected_bytes
    }
}

pub fn nayr_detect_frame(image: &Canvas) -> NayrResult<Detection> {
    nayr_vision::detect_frame(image)
}

/// Full decode of a static frame: image -> verified content model.
pub fn nayr_decode_frame(dec: &Decoder, image: &Canvas) -> NayrResult<DecodedMessage> {
    let decoded: DecodedFrame = decode_static(image, dec.profile)?;
    finish_decode(dec, decoded)
}

pub fn nayr_decode_frame_png(dec: &Decoder, png: &[u8]) -> NayrResult<DecodedMessage> {
    let image = nayr_vision::read_png(png, dec.limits.max_image_dim)?;
    nayr_decode_frame(dec, &image)
}

fn finish_decode(dec: &Decoder, decoded: DecodedFrame) -> NayrResult<DecodedMessage> {
    let frame = Frame::parse(&decoded.frame_bytes, &dec.limits)?;
    if let Some(code) = nayr_wire::unsupported_feature(frame.header.flags) {
        return err(code, "frame claims a feature this build does not implement; content is not delivered");
    }
    if frame.header.frame_count != 1 || frame.header.frame_index != 0 {
        return err(ErrorCode::NotImplemented, "multi-frame messages need the temporal engine (phase D)");
    }
    let content = ContentModel::decode(&frame.body, &dec.limits)?;
    let preview = content.preview();
    Ok(DecodedMessage {
        header: frame.header,
        content,
        preview,
        visual: decoded.header,
        corrected_bytes: decoded.corrected_bytes,
        rotation: decoded.rotation,
        mean_symbol_margin: decoded.mean_symbol_margin,
        frame_confidence: decoded.frame_confidence,
    })
}

/// `nayr_validate_frame(frame)`: structural and CRC validation only.
pub fn nayr_validate_frame(bytes: &[u8]) -> NayrResult<FrameHeader> {
    let limits = Limits::default();
    let frame = Frame::parse(bytes, &limits)?;
    Ok(frame.header)
}

/// `nayr_validate_message(message)`: body must be a valid, hash-verified
/// content model.
pub fn nayr_validate_message(body: &[u8]) -> NayrResult<ContentModel> {
    ContentModel::decode(body, &Limits::default())
}


pub fn default_profile() -> StaticProfile {
    NVGF_STATIC_1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(text: &str, width: u32) {
        let enc = nayr_create_encoder(NVGF_STATIC_1).unwrap();
        let dec = nayr_create_decoder(NVGF_STATIC_1).unwrap();
        let msg = nayr_encode_text(&enc, text).unwrap();
        let canvas = nayr_render(&enc, &msg, width).unwrap();
        let got = nayr_decode_frame(&dec, &canvas).unwrap();
        assert_eq!(got.content.payload, text.as_bytes());
        assert_eq!(got.content.content_type, ContentType::Text);
        assert_eq!(got.header.message_type, MessageType::Data);
    }

    #[test]
    fn sdk_roundtrip_several_sizes() {
        for width in [512u32, 700, 900, 1200] {
            roundtrip("NAYR SDK roundtrip", width);
        }
    }

    #[test]
    fn arabic_and_utf8_content() {
        roundtrip("تقنية الاتصال البصري NAYR - إصدار 1", 900);
    }

    #[test]
    fn capacity_is_enforced_not_truncated() {
        let enc = nayr_create_encoder(NVGF_STATIC_1).unwrap();
        let cap = enc.profile.frame_capacity();
        let too_long = "x".repeat(cap);
        let e = nayr_encode_text(&enc, &too_long).unwrap_err();
        assert_eq!(e.code, ErrorCode::LimitExceeded);
        // the largest text payload that actually fits, measured by encoding
        let max = nayr_max_payload(&enc, ContentType::Text).unwrap();
        assert!(max < cap, "max payload {} should be below frame capacity {}", max, cap);
        let msg = nayr_encode_text(&enc, &"y".repeat(max)).unwrap();
        assert!(msg.frame_bytes.len() <= cap);
        assert_eq!(nayr_encode_text(&enc, &"y".repeat(max + 1)).unwrap_err().code, ErrorCode::LimitExceeded);
    }

    #[test]
    fn capabilities_report_what_is_implemented() {
        let caps = nayr_get_capabilities();
        assert!(caps.static_encode && caps.static_decode);
        assert!(caps.sequential_transfer, "phase D is implemented");
        assert!(caps.authenticated_sessions, "phase F is implemented");
        assert!(!caps.compression, "compression is not implemented and says so");
    }

    #[test]
    fn tampered_image_is_rejected() {
        let enc = nayr_create_encoder(NVGF_STATIC_1).unwrap();
        let dec = nayr_create_decoder(NVGF_STATIC_1).unwrap();
        let msg = nayr_encode_text(&enc, "tamper test").unwrap();
        let mut canvas = nayr_render(&enc, &msg, 800).unwrap();
        canvas.fill_rect(0.0, 300.0, 800.0, 420.0, 255);
        match nayr_decode_frame(&dec, &canvas) {
            Ok(m) => panic!("damaged frame decoded as {:?}", m.content.payload),
            Err(e) => assert!(
                e.code == ErrorCode::EccUncorrectable
                    || e.code == ErrorCode::FrameNotFound
                    || e.code == ErrorCode::SymbolError
                    || e.code == ErrorCode::HashMismatch
                    || e.code == ErrorCode::LowConfidence
                    || e.code == ErrorCode::FrameCrcMismatch,
                "unexpected error {}",
                e
            ),
        }
    }
}
