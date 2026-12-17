//! # NAYR flat API and C ABI
//!
//! One small, platform-neutral surface over the engines, usable from C, from
//! Kotlin/Java through JNI, and from JavaScript through WebAssembly. Everything
//! here works on **frame bytes** and on **grayscale pixels**, never on host
//! objects, so a binding written on any platform calls exactly the same code
//! path and produces byte-identical output.
//!
//! The C ABI is the lowest common denominator: integers, pointers and lengths.
//! Errors are returned as NAYR error codes (see `protocol/error-codes.md`) and
//! the matching message is available from [`nayr_last_error`].

use nayr_core::{ErrorCode, Limits, NayrError};
use nayr_data::{ContentModel, ContentType};
use nayr_decoder::decode_static;
use nayr_render::{render_static, Canvas, RenderOptions};
use nayr_sdk::{nayr_create_encoder, nayr_encode_frame, SequenceReader};
use nayr_security::{
    fingerprint_of, handshake_accept_confirm, handshake_finish, handshake_initiate,
    handshake_respond, Identity, ReplayWindow, Role, SecureSession,
};
use std::ffi::{c_char, CStr, CString};
use std::sync::Mutex;

/// Version of the C ABI itself. Bumped only on a breaking change.
pub const NAYR_ABI_VERSION: u32 = 1;

/// Fixed session and sequence used by the shared test vectors, so every
/// platform produces byte-identical frames.
pub const VECTOR_SESSION: [u8; 16] = [0x11; 16];
pub const VECTOR_SEQUENCE: u32 = 1;

thread_local! {
    static LAST_ERROR: Mutex<CString> = Mutex::new(CString::new("").unwrap());
}

fn set_last_error(msg: &str) {
    let c = CString::new(msg.replace('\0', " ")).unwrap_or_else(|_| CString::new("error").unwrap());
    LAST_ERROR.with(|e| *e.lock().unwrap() = c);
}

fn fail(e: NayrError) -> i32 {
    set_last_error(&format!("{}: {}", e.code.name(), e.message));
    e.code.code() as i32
}

fn fail_code(code: ErrorCode, msg: &str) -> i32 {
    set_last_error(&format!("{}: {}", code.name(), msg));
    code.code() as i32
}

/// The engines this build actually contains, in load order. Reported so a
/// binding can show what it is running on instead of guessing.
pub const ENGINES: [&str; 13] = [
    "core",
    "data",
    "wire",
    "recovery",
    "profiles",
    "geometry",
    "render",
    "vision",
    "decoder",
    "temporal",
    "security",
    "sdk",
    "ffi",
];

// ---------------------------------------------------------------------------
// Flat Rust API (used by the WASM and JNI wrappers)
// ---------------------------------------------------------------------------

/// Encode UTF-8 text into one NAYR/1 frame (header + body + CRC).
pub fn encode_text(text: &str) -> Result<Vec<u8>, NayrError> {
    let enc = nayr_create_encoder(nayr_sdk::default_profile())?;
    let model = ContentModel::new(ContentType::Text, text.as_bytes().to_vec());
    let msg = nayr_encode_frame(&enc, &model, VECTOR_SESSION, VECTOR_SEQUENCE)?;
    Ok(msg.frame_bytes)
}

/// Verify a NAYR/1 frame and return its payload. Fails with the specific code
/// (`FRAME_CRC_MISMATCH`, `HASH_MISMATCH`, ...) when anything is wrong.
pub fn decode_frame(frame: &[u8]) -> Result<Vec<u8>, NayrError> {
    let limits = Limits::default();
    let f = nayr_wire::Frame::parse(frame, &limits)?;
    let model = ContentModel::decode(&f.body, &limits)?;
    Ok(model.payload)
}

/// Encode text into as many frames as it needs. Returns the frames
/// length-prefixed (u32 big-endian) so one buffer carries the whole sequence.
pub fn encode_sequence(text: &str) -> Result<(Vec<u8>, u32), NayrError> {
    let enc = nayr_create_encoder(nayr_sdk::default_profile())?;
    let model = ContentModel::new(ContentType::Text, text.as_bytes().to_vec());
    let frames = nayr_sdk::nayr_encode_sequence(&enc, &model, VECTOR_SESSION, VECTOR_SEQUENCE, None)?;
    let mut out = Vec::new();
    for f in &frames {
        out.extend_from_slice(&(f.frame_bytes.len() as u32).to_be_bytes());
        out.extend_from_slice(&f.frame_bytes);
    }
    Ok((out, frames.len() as u32))
}

/// Reassemble a length-prefixed sequence. Fails with `MISSING_FRAMES` if any
/// frame is absent: an incomplete transfer never yields content.
pub fn decode_sequence(buf: &[u8], count: u32) -> Result<Vec<u8>, NayrError> {
    let limits = Limits::default();
    let mut reader = SequenceReader::new(limits.clone());
    let mut off = 0usize;
    let mut seen = 0u32;
    while off + 4 <= buf.len() {
        let mut l = [0u8; 4];
        l.copy_from_slice(&buf[off..off + 4]);
        let len = u32::from_be_bytes(l) as usize;
        off += 4;
        if off + len > buf.len() {
            return Err(NayrError::new(ErrorCode::TruncatedFrame, "sequence buffer ends inside a frame"));
        }
        reader.accept_frame_bytes(&buf[off..off + len], &limits)?;
        off += len;
        seen += 1;
    }
    if seen != count {
        return Err(NayrError::new(
            ErrorCode::InvalidFrameCount,
            format!("buffer holds {seen} frames, header says {count}"),
        ));
    }
    let res = reader.finish()?;
    Ok(res.content.payload)
}

/// Render frame bytes to a grayscale image (8 bits per pixel, row major).
pub fn render_gray(frame: &[u8], width: u32) -> Result<(u32, u32, Vec<u8>), NayrError> {
    // Renders any valid frame, including one fragment of a longer sequence,
    // because the renderer only needs the frame bytes and the profile.
    let profile = nayr_sdk::default_profile();
    if frame.len() > profile.frame_capacity() {
        return Err(NayrError::new(
            ErrorCode::LimitExceeded,
            format!("frame is {} bytes, profile holds {}", frame.len(), profile.frame_capacity()),
        ));
    }
    let r = render_static(profile, frame, RenderOptions { target_width_px: width })?;
    Ok((r.canvas.width, r.canvas.height, r.canvas.px))
}

/// Decode a grayscale image back to frame bytes. This is the whole optical
/// path: locate, deskew, sample, correct, verify.
pub fn decode_gray(px: &[u8], width: u32, height: u32) -> Result<Vec<u8>, NayrError> {
    if px.len() != (width as usize) * (height as usize) {
        return Err(NayrError::new(ErrorCode::InvalidArgument, "pixel buffer does not match dimensions"));
    }
    let profile = nayr_sdk::default_profile();
    let canvas = Canvas { width, height, px: px.to_vec() };
    let d = decode_static(&canvas, profile)?;
    Ok(d.frame_bytes)
}

/// Full round trip on this platform: text -> frame -> image -> frame -> text.
pub fn optical_roundtrip(text: &str) -> Result<String, NayrError> {
    let frame = encode_text(text)?;
    let (w, h, px) = render_gray(&frame, 640)?;
    let back = decode_gray(&px, w, h)?;
    if back != frame {
        return Err(NayrError::new(ErrorCode::HashMismatch, "decoded frame differs from the rendered one"));
    }
    let payload = decode_frame(&back)?;
    String::from_utf8(payload).map_err(|_| NayrError::new(ErrorCode::InvalidContentModel, "payload is not UTF-8"))
}

/// Run the engine self-test: encode/decode, tamper rejection, sequential
/// transfer, handshake, AEAD, replay. Returns 0 when every check passes.
pub fn selftest() -> i32 {
    let mut checks = 0u32;
    let fail = |code: ErrorCode, msg: &str| {
        set_last_error(&format!("selftest: {}: {}", code.name(), msg));
        code.code() as i32
    };

    // 1. text round trip
    let frame = match encode_text("NAYR selftest") {
        Ok(f) => f,
        Err(e) => return fail(e.code, &e.message),
    };
    checks += 1;
    match decode_frame(&frame) {
        Ok(p) if p == b"NAYR selftest" => checks += 1,
        Ok(_) => return fail(ErrorCode::HashMismatch, "payload changed"),
        Err(e) => return fail(e.code, &e.message),
    }

    // 2. tampering must be refused
    let mut bad = frame.clone();
    let n = bad.len();
    bad[n - 3] ^= 0x40;
    if decode_frame(&bad).is_ok() {
        return fail(ErrorCode::FrameCrcMismatch, "corrupted frame was accepted");
    }
    checks += 1;

    // 3. sequential transfer with a missing frame
    let long: String = std::iter::repeat("NAYR sequence. ").take(60).collect();
    let (seq, count) = match encode_sequence(&long) {
        Ok(v) => v,
        Err(e) => return fail(e.code, &e.message),
    };
    if count < 2 {
        return fail(ErrorCode::InvalidFrameCount, "sequence did not split");
    }
    checks += 1;
    match decode_sequence(&seq, count) {
        Ok(p) if p == long.as_bytes() => checks += 1,
        Ok(_) => return fail(ErrorCode::HashMismatch, "sequence payload changed"),
        Err(e) => return fail(e.code, &e.message),
    }

    // 4. handshake + AEAD both ways + replay refusal
    let a = Identity::from_seed(&[1u8; 32]);
    let b = Identity::from_seed(&[2u8; 32]);
    let init = handshake_initiate(&a, &b.public(), &[3u8; 32], &[4u8; 16]);
    let resp = match handshake_respond(&b, &a.public(), &[5u8; 32], &init.hello) {
        Ok(r) => r,
        Err(e) => return fail(e.code(), &e.to_string()),
    };
    let (ka, confirm) = match handshake_finish(&init, &resp.reply) {
        Ok(v) => v,
        Err(e) => return fail(e.code(), &e.to_string()),
    };
    if handshake_accept_confirm(&resp, &confirm).is_err() {
        return fail(ErrorCode::SessionMismatch, "confirm rejected");
    }
    if ka.k_i2r != resp.keys.k_i2r || ka.session_id != resp.keys.session_id {
        return fail(ErrorCode::SessionMismatch, "key agreement mismatch");
    }
    checks += 1;
    let mut ia = SecureSession::new(ka, Role::Initiator);
    let mut rb = SecureSession::new(resp.keys.clone(), Role::Responder);
    let sealed = match ia.seal(b"hdr", b"secret") {
        Ok(s) => s,
        Err(e) => return fail(e.code(), &e.to_string()),
    };
    match rb.open(b"hdr", &sealed) {
        Ok(p) if p == b"secret" => checks += 1,
        _ => return fail(ErrorCode::SessionMismatch, "AEAD round trip failed"),
    }
    if rb.open(b"hdr", &sealed).is_ok() {
        return fail(ErrorCode::SequenceMismatch, "replayed frame was accepted");
    }
    checks += 1;
    let mut w = ReplayWindow::new();
    if w.accept(7).is_err() || w.accept(7).is_ok() {
        return fail(ErrorCode::SequenceMismatch, "replay window failed");
    }
    checks += 1;

    // 5. identity fingerprints differ per key
    if fingerprint_of(&a.public()) == fingerprint_of(&b.public()) {
        return fail(ErrorCode::SessionMismatch, "two keys share a fingerprint");
    }
    checks += 1;

    // 6. optical round trip
    match optical_roundtrip("NAYR optical") {
        Ok(s) if s == "NAYR optical" => checks += 1,
        Ok(_) => return fail(ErrorCode::HashMismatch, "optical payload changed"),
        Err(e) => return fail(e.code, &e.message),
    }

    set_last_error(&format!("selftest ok: {checks} checks"));
    0
}

/// Encode arbitrary bytes with a declared content type (1 text, 2 binary,
/// 3 json, 4 file, 5 uri, 6 vcard, 7 ticket) and an optional UTF-8 label.
pub fn encode_bytes(
    content_type: u32,
    label: Option<&str>,
    data: &[u8],
) -> Result<Vec<u8>, NayrError> {
    let ct = ContentType::from_u8(content_type as u8).ok_or_else(|| {
        NayrError::new(ErrorCode::UnsupportedContentType, format!("content type {content_type} is not defined"))
    })?;
    let enc = nayr_create_encoder(nayr_sdk::default_profile())?;
    let mut payload = nayr_sdk::Payload::new(ct, data.to_vec());
    if let Some(l) = label {
        payload = payload.with_label(l);
    }
    let msg = nayr_sdk::nayr_encode_payload(&enc, &payload)?;
    Ok(msg.frame_bytes)
}

/// Decode a frame to bytes, content type and label.
pub fn decode_payload(frame: &[u8]) -> Result<(nayr_sdk::Payload, u32), NayrError> {
    let p = nayr_sdk::nayr_decode_payload(frame)?;
    let t = p.content_type as u32;
    Ok((p, t))
}

/// Number of checks [`selftest`] performs, for bindings that report it.
pub const SELFTEST_CHECKS: u32 = 10;

// ---------------------------------------------------------------------------
// C ABI
// ---------------------------------------------------------------------------

/// # Safety
/// `out` must be writable for `out_cap` bytes; `out_len` must be writable.
unsafe fn copy_out(data: &[u8], out: *mut u8, out_cap: usize, out_len: *mut usize) -> i32 {
    if out_len.is_null() {
        return fail_code(ErrorCode::InvalidArgument, "out_len is null");
    }
    if out.is_null() || out_cap < data.len() {
        *out_len = data.len();
        return fail_code(ErrorCode::LimitExceeded, "output buffer too small");
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), out, data.len());
    *out_len = data.len();
    0
}

/// # Safety
/// `ptr`/`len` must describe a readable buffer.
unsafe fn slice<'a>(ptr: *const u8, len: usize) -> Result<&'a [u8], i32> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(fail_code(ErrorCode::InvalidArgument, "null pointer with non-zero length"));
    }
    Ok(std::slice::from_raw_parts(ptr, len))
}

/// Allocate `len` bytes for a caller (the WebAssembly build has no other way to
/// hand a buffer to JavaScript). Release with [`nayr_free`].
#[no_mangle]
pub extern "C" fn nayr_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let layout = std::alloc::Layout::from_size_align(len, 1).expect("layout");
    unsafe { std::alloc::alloc(layout) }
}

/// # Safety
/// `ptr` must come from [`nayr_alloc`] with the same `len`.
#[no_mangle]
pub unsafe extern "C" fn nayr_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    let layout = std::alloc::Layout::from_size_align_unchecked(len, 1);
    std::alloc::dealloc(ptr, layout);
}

#[no_mangle]
pub extern "C" fn nayr_abi_version() -> u32 {
    NAYR_ABI_VERSION
}

static VERSION_STRING: &str = concat!("NAYR/1 ffi abi=", "1");

#[no_mangle]
pub extern "C" fn nayr_version_string() -> *const c_char {
    // Static, NUL-terminated, valid for the life of the process.
    static BYTES: &[u8] = b"NAYR/1 ffi abi=1\0";
    let _ = VERSION_STRING;
    BYTES.as_ptr() as *const c_char
}

#[no_mangle]
pub extern "C" fn nayr_engine_count() -> u32 {
    ENGINES.len() as u32
}

#[no_mangle]
pub extern "C" fn nayr_engine_name(index: u32) -> *const c_char {
    static NAMES: [&[u8]; 13] = [
        b"core\0", b"data\0", b"wire\0", b"recovery\0", b"profiles\0", b"geometry\0",
        b"render\0", b"vision\0", b"decoder\0", b"temporal\0", b"security\0", b"sdk\0", b"ffi\0",
    ];
    if (index as usize) < NAMES.len() {
        NAMES[index as usize].as_ptr() as *const c_char
    } else {
        std::ptr::null()
    }
}

#[no_mangle]
pub extern "C" fn nayr_last_error() -> *const c_char {
    LAST_ERROR.with(|e| e.lock().unwrap().as_ptr())
}

/// Bytes of text that fit one frame of the default profile.
#[no_mangle]
pub extern "C" fn nayr_max_text_bytes() -> u32 {
    match nayr_create_encoder(nayr_sdk::default_profile()) {
        Ok(enc) => nayr_sdk::nayr_max_payload(&enc, ContentType::Text).unwrap_or(0) as u32,
        Err(_) => 0,
    }
}

/// # Safety
/// See [`copy_out`].
#[no_mangle]
pub unsafe extern "C" fn nayr_encode_text(
    text: *const u8,
    text_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let t = match slice(text, text_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    let s = match std::str::from_utf8(t) {
        Ok(s) => s,
        Err(_) => return fail_code(ErrorCode::InvalidArgument, "input is not UTF-8"),
    };
    match encode_text(s) {
        Ok(frame) => copy_out(&frame, out, out_cap, out_len),
        Err(e) => fail(e),
    }
}

/// # Safety
/// See [`copy_out`].
#[no_mangle]
pub unsafe extern "C" fn nayr_decode_frame(
    frame: *const u8,
    frame_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let f = match slice(frame, frame_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    match decode_frame(f) {
        Ok(p) => copy_out(&p, out, out_cap, out_len),
        Err(e) => fail(e),
    }
}

/// # Safety
/// See [`copy_out`].
#[no_mangle]
pub unsafe extern "C" fn nayr_encode_sequence(
    text: *const u8,
    text_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
    out_frames: *mut u32,
) -> i32 {
    let t = match slice(text, text_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    let s = match std::str::from_utf8(t) {
        Ok(s) => s,
        Err(_) => return fail_code(ErrorCode::InvalidArgument, "input is not UTF-8"),
    };
    match encode_sequence(s) {
        Ok((buf, count)) => {
            if !out_frames.is_null() {
                *out_frames = count;
            }
            copy_out(&buf, out, out_cap, out_len)
        }
        Err(e) => fail(e),
    }
}

/// # Safety
/// See [`copy_out`].
#[no_mangle]
pub unsafe extern "C" fn nayr_decode_sequence(
    buf: *const u8,
    buf_len: usize,
    frame_count: u32,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let b = match slice(buf, buf_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    match decode_sequence(b, frame_count) {
        Ok(p) => copy_out(&p, out, out_cap, out_len),
        Err(e) => fail(e),
    }
}

/// # Safety
/// `out_px` must be writable for `out_cap` bytes; `out_w`/`out_h` writable.
#[no_mangle]
pub unsafe extern "C" fn nayr_render_gray(
    frame: *const u8,
    frame_len: usize,
    width: u32,
    out_px: *mut u8,
    out_cap: usize,
    out_w: *mut u32,
    out_h: *mut u32,
    out_len: *mut usize,
) -> i32 {
    let f = match slice(frame, frame_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    match render_gray(f, width) {
        Ok((w, h, px)) => {
            if !out_w.is_null() {
                *out_w = w;
            }
            if !out_h.is_null() {
                *out_h = h;
            }
            copy_out(&px, out_px, out_cap, out_len)
        }
        Err(e) => fail(e),
    }
}

/// # Safety
/// See [`copy_out`].
#[no_mangle]
pub unsafe extern "C" fn nayr_decode_gray(
    px: *const u8,
    width: u32,
    height: u32,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let n = (width as usize) * (height as usize);
    let p = match slice(px, n) {
        Ok(s) => s,
        Err(c) => return c,
    };
    match decode_gray(p, width, height) {
        Ok(frame) => copy_out(&frame, out, out_cap, out_len),
        Err(e) => fail(e),
    }
}

/// # Safety
/// `text` must be a NUL-terminated UTF-8 string; `out` writable for `out_cap`.
#[no_mangle]
pub unsafe extern "C" fn nayr_optical_roundtrip(
    text: *const c_char,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    if text.is_null() {
        return fail_code(ErrorCode::InvalidArgument, "text is null");
    }
    let s = match CStr::from_ptr(text).to_str() {
        Ok(s) => s,
        Err(_) => return fail_code(ErrorCode::InvalidArgument, "text is not UTF-8"),
    };
    match optical_roundtrip(s) {
        Ok(r) => copy_out(r.as_bytes(), out, out_cap, out_len),
        Err(e) => fail(e),
    }
}

/// # Safety
/// See [`copy_out`].
#[no_mangle]
pub unsafe extern "C" fn nayr_encode_bytes(
    content_type: u32,
    label: *const u8,
    label_len: usize,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let d = match slice(data, data_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    let l = match slice(label, label_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    let label = if l.is_empty() { None } else { std::str::from_utf8(l).ok() };
    match encode_bytes(content_type, label, d) {
        Ok(frame) => copy_out(&frame, out, out_cap, out_len),
        Err(e) => fail(e),
    }
}

/// # Safety
/// See [`copy_out`]. `out_type` must be writable.
#[no_mangle]
pub unsafe extern "C" fn nayr_decode_payload(
    frame: *const u8,
    frame_len: usize,
    out_data: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
    out_type: *mut u32,
    out_label: *mut u8,
    out_label_cap: usize,
    out_label_len: *mut usize,
) -> i32 {
    let f = match slice(frame, frame_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    match decode_payload(f) {
        Ok((p, t)) => {
            if !out_type.is_null() {
                *out_type = t;
            }
            let label = p.label.clone().unwrap_or_default().into_bytes();
            if !out_label_len.is_null() {
                *out_label_len = label.len();
            }
            if !out_label.is_null() && out_label_cap >= label.len() {
                std::ptr::copy_nonoverlapping(label.as_ptr(), out_label, label.len());
            }
            copy_out(&p.data, out_data, out_cap, out_len)
        }
        Err(e) => fail(e),
    }
}

#[no_mangle]
pub extern "C" fn nayr_selftest() -> i32 {
    selftest()
}

#[no_mangle]
pub extern "C" fn nayr_selftest_checks() -> u32 {
    SELFTEST_CHECKS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_api_roundtrips() {
        let frame = encode_text("hello").unwrap();
        assert_eq!(decode_frame(&frame).unwrap(), b"hello");
        let (seq, n) = encode_sequence(&"x".repeat(2000)).unwrap();
        assert!(n > 1);
        assert_eq!(decode_sequence(&seq, n).unwrap(), "x".repeat(2000).into_bytes());
    }

    #[test]
    fn any_content_type_roundtrips_with_a_label() {
        let card = "BEGIN:VCARD\nFN:Ahmed\nTEL:+201000000000\nEND:VCARD";
        let frame = encode_bytes(6, Some("بطاقة أحمد"), card.as_bytes()).unwrap();
        let (p, t) = decode_payload(&frame).unwrap();
        assert_eq!(t, 6);
        assert_eq!(p.data, card.as_bytes());
        assert_eq!(p.label.as_deref(), Some("بطاقة أحمد"));
        assert_eq!(p.as_text().as_deref(), Some(card));

        let blob: Vec<u8> = (0..64u8).collect();
        let frame = encode_bytes(2, None, &blob).unwrap();
        let (p, t) = decode_payload(&frame).unwrap();
        assert_eq!(t, 2);
        assert_eq!(p.data, blob);
        assert!(p.label.is_none());
        assert!(p.as_text().is_none(), "binary is not text");
    }

    #[test]
    fn selftest_passes() {
        assert_eq!(selftest(), 0);
    }

    #[test]
    fn optical_path_roundtrips() {
        assert_eq!(optical_roundtrip("مرحبا NAYR").unwrap(), "مرحبا NAYR");
    }

    #[test]
    fn c_abi_reports_buffer_needs() {
        let frame = encode_text("abc").unwrap();
        let mut out = vec![0u8; 0];
        let mut len = 0usize;
        let rc = unsafe {
            nayr_encode_text(b"abc".as_ptr(), 3, out.as_mut_ptr(), 0, &mut len)
        };
        assert_eq!(rc, ErrorCode::LimitExceeded.code() as i32);
        assert_eq!(len, frame.len());
        out.resize(len, 0);
        let rc = unsafe {
            nayr_encode_text(b"abc".as_ptr(), 3, out.as_mut_ptr(), out.len(), &mut len)
        };
        assert_eq!(rc, 0);
        assert_eq!(&out[..len], &frame[..]);
    }
}

// ---------------------------------------------------------------------------
// Multi-frame receiver (stateful, keyed by handle) and owned strings
// ---------------------------------------------------------------------------

static NEXT_READER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static READERS: Mutex<Option<std::collections::HashMap<u64, SequenceReader>>> = Mutex::new(None);

fn with_readers<T>(f: impl FnOnce(&mut std::collections::HashMap<u64, SequenceReader>) -> T) -> T {
    let mut g = READERS.lock().unwrap();
    if g.is_none() {
        *g = Some(std::collections::HashMap::new());
    }
    f(g.as_mut().unwrap())
}

fn owned(s: &str) -> *mut c_char {
    CString::new(s.replace('\0', " ")).map(|c| c.into_raw()).unwrap_or(std::ptr::null_mut())
}

/// Release a string returned by this library (`nayr_reader_progress`,
/// `nayr_reader_finish`). Never free strings this library did not allocate.
///
/// # Safety
/// `ptr` must come from this library and be freed exactly once.
#[no_mangle]
pub unsafe extern "C" fn nayr_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

#[no_mangle]
pub extern "C" fn nayr_reader_new() -> u64 {
    let h = NEXT_READER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    with_readers(|m| m.insert(h, SequenceReader::new(Limits::default())));
    h
}

/// Feed one decoded frame. Returns 0 stored, 1 duplicate, 2 complete,
/// 3 foreign, or a negative NAYR error code.
///
/// # Safety
/// `ptr`/`len` must describe a readable buffer.
#[no_mangle]
pub unsafe extern "C" fn nayr_reader_accept(handle: u64, ptr: *const u8, len: usize) -> i32 {
    let data = match slice(ptr, len) {
        Ok(d) => d,
        Err(c) => return -c,
    };
    let limits = Limits::default();
    let mut err: Option<i32> = None;
    let outcome = with_readers(|m| match m.get_mut(&handle) {
        Some(r) => match r.accept_frame_bytes(data, &limits) {
            Ok(o) => Some(o as i32),
            Err(e) => {
                err = Some(-(e.code.code() as i32));
                None
            }
        },
        None => None,
    });
    match (outcome, err) {
        (Some(o), _) => o,
        (None, Some(c)) => {
            set_last_error("reader rejected the frame");
            c
        }
        (None, None) => {
            set_last_error("unknown reader handle");
            -(ErrorCode::InvalidArgument.code() as i32)
        }
    }
}

/// `received|total|missing,csv|duplicates`, owned by the caller (free with
/// `nayr_string_free`).
#[no_mangle]
pub extern "C" fn nayr_reader_progress(handle: u64) -> *mut c_char {
    let p = with_readers(|m| m.get(&handle).map(|r| r.progress()));
    match p {
        Some(p) => {
            let missing: Vec<String> = p.missing.iter().map(|i| i.to_string()).collect();
            owned(&format!("{}|{}|{}|{}", p.received, p.total, missing.join(","), p.duplicates))
        }
        None => {
            set_last_error("unknown reader handle");
            std::ptr::null_mut()
        }
    }
}

/// The reassembled payload, or NULL while frames are missing.
#[no_mangle]
pub extern "C" fn nayr_reader_finish(handle: u64) -> *mut c_char {
    let res = with_readers(|m| m.get(&handle).map(|r| r.finish()));
    match res {
        Some(Ok(r)) => owned(&String::from_utf8_lossy(&r.content.payload)),
        Some(Err(e)) => {
            set_last_error(&format!("{}: {}", e.code.name(), e.message));
            std::ptr::null_mut()
        }
        None => {
            set_last_error("unknown reader handle");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "C" fn nayr_reader_free(handle: u64) {
    with_readers(|m| m.remove(&handle));
}

// ---------------------------------------------------------------------------
// NAYR-MOTION-1: stream packing, frame rendering and a stateful reader
// ---------------------------------------------------------------------------

use nayr_motion::{decode_with, render_with, Config as MotionConfig, Frame as MotionFrame};

/// Pack a message into a motion stream: `u32 length | u8 type | u8 label_len |
/// label | data`, then split into 16-bit words, one per frame. The frame index
/// comes from the position in the stream.
pub fn motion_encode_stream(content_type: u8, label: Option<&str>, data: &[u8]) -> Vec<u8> {
    let label = label.unwrap_or("").as_bytes();
    let mut out = Vec::with_capacity(6 + label.len() + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.push(content_type);
    out.push(label.len() as u8);
    out.extend_from_slice(label);
    out.extend_from_slice(data);
    out
}

/// Number of frames a motion stream needs (two bytes per frame).
pub fn motion_frame_count(stream: &[u8]) -> usize {
    (stream.len() + 1) / 2
}

fn motion_word(stream: &[u8], frame: usize) -> u16 {
    let i = frame * 2;
    let hi = *stream.get(i).unwrap_or(&0) as u16;
    let lo = *stream.get(i + 1).unwrap_or(&0) as u16;
    (hi << 8) | lo
}

/// Render one motion frame of a stream at `size` pixels square.
pub fn motion_render_frame(stream: &[u8], frame: usize, size: u32) -> (u32, u32, Vec<u8>) {
    let cfg = MotionConfig::shipped();
    let index = (frame % 16) as u8;
    let f = MotionFrame { index, payload: motion_word(stream, frame) as u32 };
    let canvas = render_with(cfg, &f, size);
    (canvas.width, canvas.height, canvas.px)
}

// ---- emblem (NAYR-EMBLEM-1) ---------------------------------------------

/// The bytes an emblem carries: the same framing a motion stream uses, so both
/// hand the receiving app the same thing.
pub fn emblem_encode_stream(content_type: u8, label: Option<&str>, data: &[u8]) -> Vec<u8> {
    motion_encode_stream(content_type, label, data)
}

/// Render an emblem. `size` is the image side in pixels.
pub fn emblem_render(stream: &[u8], size: u32) -> (u32, u32, Vec<u8>) {
    let cfg = nayr_emblem::EmblemConfig::shipped();
    let canvas = nayr_emblem::render(&cfg, stream, size);
    (canvas.width, canvas.height, canvas.px)
}

/// Read an emblem back. Returns the framed payload bytes.
pub fn emblem_decode(px: &[u8], width: u32, height: u32) -> Result<Vec<u8>, NayrError> {
    let cfg = nayr_emblem::EmblemConfig::shipped();
    let canvas = nayr_emblem::Canvas { width, height, px: px.to_vec() };
    nayr_emblem::decode(&cfg, &canvas).map_err(|e| NayrError::new(ErrorCode::FrameNotFound, &e))
}

/// Bytes an emblem carries, for a given image side.
pub fn emblem_capacity(size: u32) -> usize {
    nayr_emblem::EmblemConfig::shipped().capacity_bytes(size)
}

// ---- optical (NAYR-OPTICAL-1) -------------------------------------------

/// The bytes an optical code carries: the same framing the emblem uses.
pub fn optical_encode_stream(content_type: u8, label: Option<&str>, data: &[u8]) -> Vec<u8> {
    emblem_encode_stream(content_type, label, data)
}

/// Render an optical code. `size` is the image side in pixels.
///
/// A payload that does not fit is an error, never a blank mark: drawing an empty
/// code and calling it success is exactly the kind of quiet lie this format
/// exists to avoid.
pub fn optical_render(stream: &[u8], size: u32) -> Result<(u32, u32, Vec<u8>), NayrError> {
    // The shipped optical shape is the approved dotted-ring mark: concentric
    // rings of dots inside one solid outer ring, with a centre anchor. This is
    // NAYR-EMBLEM-1; the curved-path engine stays built and tested but is not
    // what the app draws.
    let cfg = nayr_emblem::EmblemConfig::shipped();
    if stream.len() > cfg.capacity_bytes(size) {
        return Err(NayrError::new(
            ErrorCode::LimitExceeded,
            &format!(
                "payload is {} bytes; one optical code carries {} at {size} px",
                stream.len(),
                cfg.capacity_bytes(size)
            ),
        ));
    }
    let canvas = nayr_emblem::render(&cfg, stream, size);
    Ok((canvas.width, canvas.height, canvas.px))
}

/// The approved colours: data dots dark, frame and anchor violet, light paper.
pub const OPTICAL_DOT: [u8; 3] = [0x11, 0x11, 0x11];
pub const OPTICAL_MARK: [u8; 3] = [0x5B, 0x2B, 0xFF];
pub const OPTICAL_PAPER: [u8; 3] = [0xFF, 0xFF, 0xFF];

/// Render an optical code in its approved colours: the data dots are dark, the
/// solid outer ring, the index wedge and the centre anchor are violet.
///
/// The dots and the frame come from two renderings of the same geometry, so the
/// two colours can never be swapped by accident: the frame is what the detector
/// locks onto and the dots are what carry the bits.
pub fn optical_render_rgb(stream: &[u8], size: u32) -> Result<(u32, u32, Vec<u8>), NayrError> {
    let cfg = nayr_emblem::EmblemConfig::shipped();
    if stream.len() > cfg.capacity_bytes(size) {
        return Err(NayrError::new(
            ErrorCode::LimitExceeded,
            &format!(
                "payload is {} bytes; one optical code carries {} at {size} px",
                stream.len(),
                cfg.capacity_bytes(size)
            ),
        ));
    }
    let full = nayr_emblem::render(&cfg, stream, size);
    let marks = nayr_emblem::render_marks(&cfg, size);
    let mut rgb = Vec::with_capacity(full.px.len() * 3);
    for (i, &v) in full.px.iter().enumerate() {
        let c = if v == 0 {
            OPTICAL_PAPER
        } else if marks.px[i] != 0 {
            OPTICAL_MARK
        } else {
            OPTICAL_DOT
        };
        rgb.extend_from_slice(&c);
    }
    Ok((full.width, full.height, rgb))
}

/// Is this a plausible framed payload? The emblem decoder has no checksum of its
/// own, so a wrong-polarity read can return confident garbage; the frame header
/// is what tells the two apart.
fn optical_plausible(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 6 {
        return None;
    }
    let len = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    let ct = bytes[4];
    let label = bytes[5] as usize;
    if !(1..=7).contains(&ct) || len > 4096 || 6 + label + len > bytes.len() {
        return None;
    }
    Some(bytes[..6 + label + len].to_vec())
}

/// Read an optical code back. The engine's own canvas is bright ink on dark,
/// while a camera or a saved image is violet ink on white, so both polarities
/// are tried and the result must look like a frame before it is accepted.
pub fn optical_decode(px: &[u8], width: u32, height: u32) -> Result<Vec<u8>, NayrError> {
    // A camera frame is not a square crop of the mark: the phone screen sits
    // somewhere in a 16:9 frame, often with a lot of room around it. Try the
    // frame as given, then the centred squares at 100%, 80% and 60%, in both
    // polarities, and accept the first reading that looks like a frame.
    for crop in [1.0f64, 0.8, 0.6] {
        for invert in [false, true] {
            let Some((cw, ch, buf)) = crop_square(px, width, height, crop, invert) else { continue };
            if let Ok(bytes) = emblem_decode(&buf, cw, ch) {
                if let Some(trimmed) = optical_plausible(&bytes) {
                    return Ok(trimmed);
                }
            }
        }
    }
    Err(NayrError::new(
        ErrorCode::FrameNotFound,
        "no optical code found in this image",
    ))
}

/// Read an optical code from packed RGB bytes (three per pixel).
///
/// The luminance is computed here, in one place, so a caller on any platform
/// cannot get the colour maths wrong on the way in.
pub fn optical_decode_rgb(rgb: &[u8], width: u32, height: u32) -> Result<Vec<u8>, NayrError> {
    let n = (width as usize) * (height as usize);
    if rgb.len() < n * 3 {
        return Err(NayrError::new(
            ErrorCode::InvalidArgument,
            "rgb buffer is shorter than width * height * 3",
        ));
    }
    let lum: Vec<u8> = (0..n)
        .map(|i| {
            let r = rgb[i * 3] as u32;
            let g = rgb[i * 3 + 1] as u32;
            let b = rgb[i * 3 + 2] as u32;
            ((r * 299 + g * 587 + b * 114) / 1000) as u8
        })
        .collect();
    optical_decode(&lum, width, height)
}

/// A centred square crop, optionally inverted. `None` when the crop would be
/// empty or the buffer does not match the declared size.
fn crop_square(px: &[u8], width: u32, height: u32, fraction: f64, invert: bool) -> Option<(u32, u32, Vec<u8>)> {
    if px.len() != (width as usize) * (height as usize) || width == 0 || height == 0 {
        return None;
    }
    let side = ((width.min(height) as f64) * fraction).round() as u32;
    if side < 64 {
        return None;
    }
    let x0 = (width - side) / 2;
    let y0 = (height - side) / 2;
    let mut out = Vec::with_capacity((side * side) as usize);
    for y in 0..side {
        let row = ((y0 + y) as usize) * width as usize + x0 as usize;
        for x in 0..side {
            let v = px[row + x as usize];
            out.push(if invert { 255 - v } else { v });
        }
    }
    Some((side, side, out))
}

/// Bytes one optical code carries at the shipping size.
pub fn optical_capacity() -> usize {
    emblem_capacity(1024)
}

/// Bytes one optical code carries at a given image side.
///
/// The curved-path code holds the same payload at every size; the argument is
/// kept so the app can ask without caring which engine answers.
pub fn optical_capacity_at(size: u32) -> usize {
    emblem_capacity(size)
}

/// Accumulates motion frames into a message.
///
/// The frame index cycles 0..15 and only marks order, so the reader keeps the
/// words in arrival order and uses the index to spot a repeat (same index twice
/// in a row: ignore it) or a jump (a new transmission started: start over).
/// That way a stream of any length reassembles, not just 16 frames.
pub struct MotionReader {
    cfg: MotionConfig,
    words: Vec<u16>,
    expected_frames: Option<usize>,
    prev_index: Option<u8>,
    decoded: usize,
    rejected: usize,
    restarts: usize,
}

impl Default for MotionReader {
    fn default() -> Self {
        Self::new()
    }
}

impl MotionReader {
    pub fn new() -> Self {
        MotionReader {
            cfg: MotionConfig::shipped(),
            words: Vec::new(),
            expected_frames: None,
            prev_index: None,
            decoded: 0,
            rejected: 0,
            restarts: 0,
        }
    }

    /// Feed one grayscale image. Returns true when the message is complete.
    pub fn accept(&mut self, px: &[u8], width: u32, height: u32) -> Result<bool, NayrError> {
        let canvas = Canvas { width, height, px: px.to_vec() };
        let d = match decode_with(self.cfg, &canvas, None) {
            Ok(d) => d,
            Err(_) => {
                self.rejected += 1;
                return Ok(false);
            }
        };
        self.decoded += 1;
        let index = d.frame.index;
        if let Some(prev) = self.prev_index {
            if prev == index {
                // Same frame shown twice: nothing new.
                return Ok(self.complete());
            }
            if (prev + 1) % 16 != index {
                // The sequence jumped: a new transmission began here.
                self.words.clear();
                self.expected_frames = None;
                self.restarts += 1;
            }
        }
        self.words.push(d.frame.payload as u16);
        self.prev_index = Some(index);
        if self.expected_frames.is_none() && self.words.len() >= 3 {
            let len = ((self.words[0] as usize) << 16) | self.words[1] as usize;
            let label_len = (self.words[2] & 0xFF) as usize;
            self.expected_frames = Some((6 + label_len + len + 1) / 2);
        }
        Ok(self.complete())
    }

    fn complete(&self) -> bool {
        match self.expected_frames {
            Some(n) => self.words.len() >= n,
            None => false,
        }
    }

    pub fn received(&self) -> usize {
        self.words.len().min(self.expected_frames.unwrap_or(self.words.len()))
    }

    pub fn expected(&self) -> usize {
        self.expected_frames.unwrap_or(0)
    }

    /// How many times the sequence restarted mid-stream.
    pub fn restarts(&self) -> usize {
        self.restarts
    }

    /// The reassembled message: `(content_type, label, data)`.
    pub fn finish(&self) -> Result<(u8, Option<String>, Vec<u8>), NayrError> {
        if !self.complete() {
            return Err(NayrError::new(ErrorCode::MissingFrames, "motion stream is not complete"));
        }
        let mut bytes = Vec::with_capacity(self.words.len() * 2);
        for w in self.words.iter() {
            bytes.extend_from_slice(&w.to_be_bytes());
        }
        if bytes.len() < 6 {
            return Err(NayrError::new(ErrorCode::TruncatedFrame, "motion stream is too short"));
        }
        let len = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        let ct = bytes[4];
        let label_len = bytes[5] as usize;
        if bytes.len() < 6 + label_len + len {
            return Err(NayrError::new(ErrorCode::TruncatedFrame, "motion stream is truncated"));
        }
        let label = String::from_utf8(bytes[6..6 + label_len].to_vec()).ok();
        let data = bytes[6 + label_len..6 + label_len + len].to_vec();
        Ok((ct, label, data))
    }
}

// ---- C ABI ---------------------------------------------------------------

/// # Safety
/// See [`copy_out`].
#[no_mangle]
pub unsafe extern "C" fn nayr_motion_encode_stream(
    content_type: u32,
    label: *const u8,
    label_len: usize,
    data: *const u8,
    data_len: usize,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let d = match slice(data, data_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    let l = match slice(label, label_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    let label = if l.is_empty() { None } else { std::str::from_utf8(l).ok() };
    let stream = motion_encode_stream(content_type as u8, label, d);
    copy_out(&stream, out, out_cap, out_len)
}

#[no_mangle]
pub extern "C" fn nayr_motion_frame_count(ptr: *const u8, len: usize) -> u32 {
    let s = match unsafe { slice(ptr, len) } {
        Ok(s) => s,
        Err(_) => return 0,
    };
    motion_frame_count(s) as u32
}

/// # Safety
/// See [`copy_out`]. `out_w`/`out_h` must be writable.
#[no_mangle]
pub unsafe extern "C" fn nayr_motion_render_frame(
    stream: *const u8,
    stream_len: usize,
    frame: u32,
    size: u32,
    out: *mut u8,
    out_cap: usize,
    out_w: *mut u32,
    out_h: *mut u32,
    out_len: *mut usize,
) -> i32 {
    let s = match slice(stream, stream_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    let (w, h, px) = motion_render_frame(s, frame as usize, size);
    if !out_w.is_null() {
        *out_w = w;
    }
    if !out_h.is_null() {
        *out_h = h;
    }
    copy_out(&px, out, out_cap, out_len)
}

static NEXT_MOTION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
static MOTION_READERS: Mutex<Option<std::collections::HashMap<u64, MotionReader>>> = Mutex::new(None);

fn with_motion<T>(f: impl FnOnce(&mut std::collections::HashMap<u64, MotionReader>) -> T) -> T {
    let mut g = MOTION_READERS.lock().unwrap();
    if g.is_none() {
        *g = Some(std::collections::HashMap::new());
    }
    f(g.as_mut().unwrap())
}

#[no_mangle]
pub extern "C" fn nayr_motion_reader_new() -> u64 {
    let h = NEXT_MOTION.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    with_motion(|m| m.insert(h, MotionReader::new()));
    h
}

/// # Safety
/// `px` must be readable for `width * height` bytes.
#[no_mangle]
pub unsafe extern "C" fn nayr_motion_reader_accept(
    handle: u64,
    px: *const u8,
    width: u32,
    height: u32,
) -> i32 {
    let n = (width as usize) * (height as usize);
    let data = match slice(px, n) {
        Ok(d) => d,
        Err(c) => return -c,
    };
    let mut done = 0;
    let mut err = None;
    with_motion(|m| match m.get_mut(&handle) {
        Some(r) => match r.accept(data, width, height) {
            Ok(true) => done = 2,
            Ok(false) => done = 0,
            Err(e) => err = Some(e.code.code() as i32),
        },
        None => err = Some(ErrorCode::InvalidArgument.code() as i32),
    });
    match err {
        Some(c) => -c,
        None => done,
    }
}

/// `received|expected`
#[no_mangle]
pub extern "C" fn nayr_motion_reader_progress(handle: u64) -> *mut c_char {
    let p = with_motion(|m| m.get(&handle).map(|r| (r.received(), r.expected())));
    match p {
        Some((r, e)) => owned(&format!("{r}|{e}")),
        None => std::ptr::null_mut(),
    }
}

/// `type:u8 | label_len:u8 | label | data` or NULL while incomplete.
#[no_mangle]
pub extern "C" fn nayr_motion_reader_finish(handle: u64) -> *mut c_char {
    let res = with_motion(|m| m.get(&handle).map(|r| r.finish()));
    match res {
        Some(Ok((ct, label, data))) => {
            let label = label.unwrap_or_default().into_bytes();
            let mut out = Vec::with_capacity(2 + label.len() + data.len());
            out.push(ct);
            out.push(label.len() as u8);
            out.extend_from_slice(&label);
            out.extend_from_slice(&data);
            owned(&String::from_utf8_lossy(&out))
        }
        _ => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "C" fn nayr_motion_reader_free(handle: u64) {
    with_motion(|m| m.remove(&handle));
}

#[cfg(test)]
mod motion_reader_tests {
    use super::*;

    /// A payload longer than 16 frames must still reassemble: the index cycles,
    /// so position comes from arrival order, not from the index.
    #[test]
    fn reassembles_a_long_stream() {
        let data = b"NAYR 2.0 motion stream, longer than sixteen frames of two bytes each.".to_vec();
        let stream = motion_encode_stream(6, Some("اختبار"), &data);
        let count = motion_frame_count(&stream);
        assert!(count > 16, "expected more than 16 frames, got {count}");
        let mut reader = MotionReader::new();
        let mut done = false;
        let mut shown = 0;
        while !done && shown < count * 2 {
            let (w, h, px) = motion_render_frame(&stream, shown, 720);
            done = reader.accept(&px, w, h).unwrap();
            shown += 1;
        }
        assert!(done, "reader never completed after {shown} frames");
        assert_eq!(reader.expected(), count);
        let (ct, label, out) = reader.finish().unwrap();
        assert_eq!(ct, 6);
        assert_eq!(label.as_deref(), Some("اختبار"));
        assert_eq!(out, data);
    }

    /// Showing the same frame twice must not corrupt the message.
    #[test]
    fn tolerates_a_repeated_frame() {
        let data = b"repeat me".to_vec();
        let stream = motion_encode_stream(1, None, &data);
        let mut reader = MotionReader::new();
        let mut done = false;
        for f in 0..motion_frame_count(&stream) {
            let (w, h, px) = motion_render_frame(&stream, f, 720);
            reader.accept(&px, w, h).unwrap();
            done = reader.accept(&px, w, h).unwrap();
        }
        assert!(done);
        assert_eq!(reader.finish().unwrap().2, data);
    }

    /// A jump back to frame zero starts a new message instead of mixing two.
    #[test]
    fn restarts_on_a_jump() {
        let a = motion_encode_stream(1, None, b"first message payload".as_slice());
        let b = motion_encode_stream(1, None, b"second".as_slice());
        let mut reader = MotionReader::new();
        for f in 0..3 {
            let (w, h, px) = motion_render_frame(&a, f, 720);
            reader.accept(&px, w, h).unwrap();
        }
        let mut done = false;
        for f in 0..motion_frame_count(&b) {
            let (w, h, px) = motion_render_frame(&b, f, 720);
            done = reader.accept(&px, w, h).unwrap();
        }
        assert!(done);
        assert_eq!(reader.finish().unwrap().2, b"second".to_vec());
    }
}

/// # Safety
/// `out` must point to `out_cap` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn nayr_emblem_render(
    stream: *const u8,
    stream_len: usize,
    size: u32,
    out: *mut u8,
    out_cap: usize,
    out_w: *mut u32,
    out_h: *mut u32,
    out_len: *mut usize,
) -> i32 {
    let s = match slice(stream, stream_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    let (w, h, px) = emblem_render(s, size);
    if !out_w.is_null() {
        *out_w = w;
    }
    if !out_h.is_null() {
        *out_h = h;
    }
    copy_out(&px, out, out_cap, out_len)
}

/// # Safety
/// `out` must point to `out_cap` writable bytes.
#[no_mangle]
pub unsafe extern "C" fn nayr_optical_render(
    stream: *const u8,
    stream_len: usize,
    size: u32,
    out: *mut u8,
    out_cap: usize,
    out_w: *mut u32,
    out_h: *mut u32,
    out_len: *mut usize,
) -> i32 {
    let s = match slice(stream, stream_len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    let (w, h, px) = match optical_render(s, size) {
        Ok(v) => v,
        Err(e) => return e.code as i32,
    };
    if !out_w.is_null() {
        *out_w = w;
    }
    if !out_h.is_null() {
        *out_h = h;
    }
    copy_out(&px, out, out_cap, out_len)
}

/// # Safety
/// `px` must point to `width * height` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn nayr_optical_decode(
    px: *const u8,
    width: u32,
    height: u32,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let len = (width as usize).saturating_mul(height as usize);
    let input = match slice(px, len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    match optical_decode(input, width, height) {
        Ok(bytes) => copy_out(&bytes, out, out_cap, out_len),
        Err(e) => e.code as i32,
    }
}

/// # Safety
/// `px` must point to `width * height` readable bytes.
#[no_mangle]
pub unsafe extern "C" fn nayr_emblem_decode(
    px: *const u8,
    width: u32,
    height: u32,
    out: *mut u8,
    out_cap: usize,
    out_len: *mut usize,
) -> i32 {
    let len = (width as usize).saturating_mul(height as usize);
    let input = match slice(px, len) {
        Ok(s) => s,
        Err(c) => return c,
    };
    match emblem_decode(input, width, height) {
        Ok(bytes) => copy_out(&bytes, out, out_cap, out_len),
        Err(e) => e.code as i32,
    }
}

#[cfg(test)]
mod optical_tint_tests {
    use super::*;
    use super::{OPTICAL_DOT, OPTICAL_MARK, OPTICAL_PAPER};

    /// The app draws the mark as violet ink on white, then reads it back as
    /// luminance. That polarity is the opposite of the engine's canvas, so this
    /// pins the behaviour the app depends on.
    #[test]
    fn violet_on_white_reads_back() {
        let stream = optical_encode_stream(1, None, b"violet roundtrip");
        let (w, h, px) = optical_render(&stream, 1024).expect("render");
        // The ring canvas is bright ink on dark, so 255 is ink: the app maps it
        // to violet and maps 0 to white, then reads the luminance back.
        let lum: Vec<u8> = px
            .iter()
            .map(|&v| {
                let t = 1.0 - v as f32 / 255.0;
                let r = 91.0 + (255.0 - 91.0) * t;
                let g = 43.0 + (255.0 - 43.0) * t;
                let b = 255.0 + (255.0 - 255.0) * t;
                (((r * 299.0 + g * 587.0 + b * 114.0) / 1000.0) as u8).max(0)
            })
            .collect();
        let got = optical_decode(&lum, w, h).expect("decode violet on white");
        assert_eq!(got, stream);
    }

    #[test]
    fn violet_exact_kotlin_math() {
        let stream = {
            let mut v = optical_encode_stream(1, None, "الكود البصري من ناير".as_bytes());
            v.truncate(49);
            v
        };
        let (w, h, px) = optical_render(&stream, 1024).expect("render");
        let ink = [91i32, 43, 255];
        let mut lum = Vec::with_capacity(px.len());
        for &v in &px {
            let t = 1.0 - v as f32 / 255.0;
            let r = (ink[0] as f32 + ((255 - ink[0]) as f32) * t).to_int();
            let g = (ink[1] as f32 + ((255 - ink[1]) as f32) * t).to_int();
            let b = (ink[2] as f32 + ((255 - ink[2]) as f32) * t).to_int();
            lum.push((((r * 299 + g * 587 + b * 114) / 1000) as u8).min(255));
        }
        let lo = *lum.iter().min().unwrap();
        let hi = *lum.iter().max().unwrap();
        eprintln!("lum lo={lo} hi={hi}");
        eprintln!("with retry: {:?}", optical_decode(&lum, w, h).map(|v| v.len()));
        let inv: Vec<u8> = lum.iter().map(|&p| 255 - p).collect();
        eprintln!("inverted: {:?}", emblem_decode(&inv, w, h).err());
    }

    trait ToInt { fn to_int(self) -> i32; }
    impl ToInt for f32 { fn to_int(self) -> i32 { self as i32 } }

    /// The approved palette, pinned: dark data dots, violet frame, light paper.
    /// If someone paints the dots violet again, this fails.
    #[test]
    fn data_dots_are_dark_and_frame_is_violet() {
        let stream = optical_encode_stream(1, None, b"colours");
        let (w, h, rgb) = optical_render_rgb(&stream, 1024).expect("render");
        let mut dot = 0usize;
        let mut mark = 0usize;
        let mut paper = 0usize;
        for px in rgb.chunks(3) {
            if px == OPTICAL_DOT {
                dot += 1;
            } else if px == OPTICAL_MARK {
                mark += 1;
            } else if px == OPTICAL_PAPER {
                paper += 1;
            }
        }
        let total = (w * h) as usize;
        assert_eq!(dot + mark + paper, total, "every pixel is one of the three colours");
        // The frame is a thin ring plus a small anchor; the dots cover far more.
        assert!(mark > 0 && dot > 0, "both layers are drawn");
        assert!(
            (mark as f64) / (total as f64) < 0.10,
            "the violet layer is only the frame and anchor: {mark} of {total}"
        );
        assert!(
            (dot as f64) / (total as f64) > 0.05,
            "the dark dots are the data layer: {dot} of {total}"
        );
        assert_eq!(OPTICAL_DOT, [0x11, 0x11, 0x11]);
        assert_eq!(OPTICAL_MARK, [0x5B, 0x2B, 0xFF]);
    }

    /// Dark dots on a light background are what the app draws and what a camera
    /// sees, so the whole read path is exercised on that pair.
    #[test]
    fn dark_dots_on_light_read_back() {
        let stream = optical_encode_stream(1, None, b"dark dots on light paper");
        let (w, h, rgb) = optical_render_rgb(&stream, 1024).expect("render");
        let lum: Vec<u8> = rgb
            .chunks(3)
            .map(|p| ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8)
            .collect();
        assert_eq!(optical_decode(&lum, w, h).expect("decode"), stream);
    }

    #[test]
    fn engine_canvas_reads_back() {
        let stream = optical_encode_stream(1, None, b"bright on dark");
        let (w, h, px) = optical_render(&stream, 1024).expect("render");
        assert_eq!(optical_decode(&px, w, h).expect("decode"), stream);
    }
}
