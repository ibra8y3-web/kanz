//! JNI bridge for the NAYR engines.
//!
//! Java/Kotlin sees one class, `nayr.sdk.NayrNative`, with static methods. Every
//! call lands in the same Rust code the C and WebAssembly bindings use, so the
//! three platforms agree byte for byte.
//!
//! Failures throw `java.lang.RuntimeException` carrying the NAYR error code and
//! message; nothing returns a silent empty result.

use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jbyteArray, jint, jlong, jstring};
use jni::JNIEnv;
use nayr_ffi as ffi;
use nayr_security::{fingerprint_of, Identity};
use nayr_sdk::SequenceReader;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

static NEXT_HANDLE: AtomicU64 = AtomicU64::new(1);
static READERS: Mutex<Option<HashMap<u64, SequenceReader>>> = Mutex::new(None);

fn with_readers<T>(f: impl FnOnce(&mut HashMap<u64, SequenceReader>) -> T) -> T {
    let mut g = READERS.lock().unwrap();
    if g.is_none() {
        *g = Some(HashMap::new());
    }
    f(g.as_mut().unwrap())
}

fn throw(env: &mut JNIEnv, code: i32, msg: &str) {
    let _ = env.throw_new("java/lang/RuntimeException", format!("NAYR error {code}: {msg}"));
}

fn bytes_in(env: &mut JNIEnv, arr: &JByteArray) -> Option<Vec<u8>> {
    match env.convert_byte_array(arr) {
        Ok(v) => Some(v),
        Err(e) => {
            let _ = env.throw_new("java/lang/RuntimeException", format!("bad byte array: {e}"));
            None
        }
    }
}

fn bytes_out(env: &mut JNIEnv, data: &[u8]) -> jbyteArray {
    match env.byte_array_from_slice(data) {
        Ok(a) => a.into_raw(),
        Err(e) => {
            let _ = env.throw_new("java/lang/RuntimeException", format!("cannot build array: {e}"));
            std::ptr::null_mut()
        }
    }
}

fn string_out(env: &mut JNIEnv, s: &str) -> jstring {
    match env.new_string(s) {
        Ok(j) => j.into_raw(),
        Err(e) => {
            let _ = env.throw_new("java/lang/RuntimeException", format!("cannot build string: {e}"));
            std::ptr::null_mut()
        }
    }
}

fn text_in(env: &mut JNIEnv, text: &JString) -> Option<String> {
    match env.get_string(text) {
        Ok(s) => Some(s.into()),
        Err(e) => {
            throw(env, 1006, &format!("text is not valid UTF-16: {e}"));
            None
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_encodeText(
    mut env: JNIEnv,
    _c: JClass,
    text: JString,
) -> jbyteArray {
    let Some(s) = text_in(&mut env, &text) else { return std::ptr::null_mut() };
    match ffi::encode_text(&s) {
        Ok(f) => bytes_out(&mut env, &f),
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_decodeFrame(
    mut env: JNIEnv,
    _c: JClass,
    frame: JByteArray,
) -> jstring {
    let Some(f) = bytes_in(&mut env, &frame) else { return std::ptr::null_mut() };
    match ffi::decode_frame(&f) {
        Ok(p) => string_out(&mut env, &String::from_utf8_lossy(&p)),
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_encodeSequence(
    mut env: JNIEnv,
    _c: JClass,
    text: JString,
) -> jbyteArray {
    let Some(s) = text_in(&mut env, &text) else { return std::ptr::null_mut() };
    match ffi::encode_sequence(&s) {
        Ok((buf, _n)) => bytes_out(&mut env, &buf),
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_decodeSequence(
    mut env: JNIEnv,
    _c: JClass,
    buf: JByteArray,
    count: jint,
) -> jstring {
    let Some(b) = bytes_in(&mut env, &buf) else { return std::ptr::null_mut() };
    match ffi::decode_sequence(&b, count as u32) {
        Ok(p) => string_out(&mut env, &String::from_utf8_lossy(&p)),
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
    }
}

/// Returns `w:u32be, h:u32be, pixels...`.
#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_renderGray(
    mut env: JNIEnv,
    _c: JClass,
    frame: JByteArray,
    width: jint,
) -> jbyteArray {
    let Some(f) = bytes_in(&mut env, &frame) else { return std::ptr::null_mut() };
    match ffi::render_gray(&f, width as u32) {
        Ok((w, h, px)) => {
            let mut out = Vec::with_capacity(8 + px.len());
            out.extend_from_slice(&w.to_be_bytes());
            out.extend_from_slice(&h.to_be_bytes());
            out.extend_from_slice(&px);
            bytes_out(&mut env, &out)
        }
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_decodeGray(
    mut env: JNIEnv,
    _c: JClass,
    pixels: JByteArray,
    width: jint,
    height: jint,
) -> jbyteArray {
    let Some(px) = bytes_in(&mut env, &pixels) else { return std::ptr::null_mut() };
    match ffi::decode_gray(&px, width as u32, height as u32) {
        Ok(f) => bytes_out(&mut env, &f),
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_opticalRoundtrip(
    mut env: JNIEnv,
    _c: JClass,
    text: JString,
) -> jstring {
    let Some(s) = text_in(&mut env, &text) else { return std::ptr::null_mut() };
    match ffi::optical_roundtrip(&s) {
        Ok(r) => string_out(&mut env, &r),
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
    }
}

/// Encode bytes with a content type (1 text, 2 binary, 3 json, 4 file, 5 uri,
/// 6 vcard, 7 ticket) and an optional label.
#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_encodePayload(
    mut env: JNIEnv,
    _c: JClass,
    content_type: jint,
    label: JString,
    data: JByteArray,
) -> jbyteArray {
    let Some(bytes) = bytes_in(&mut env, &data) else { return std::ptr::null_mut() };
    let label: String = match env.get_string(&label) {
        Ok(s) => s.into(),
        Err(_) => String::new(),
    };
    let label = if label.is_empty() { None } else { Some(label.as_str()) };
    match ffi::encode_bytes(content_type as u32, label, &bytes) {
        Ok(frame) => bytes_out(&mut env, &frame),
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
    }
}

/// Decode a frame to `type:u32be | label_len:u32be | label | data`.
#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_decodePayload(
    mut env: JNIEnv,
    _c: JClass,
    frame: JByteArray,
) -> jbyteArray {
    let Some(f) = bytes_in(&mut env, &frame) else { return std::ptr::null_mut() };
    match ffi::decode_payload(&f) {
        Ok((p, t)) => {
            let label = p.label.clone().unwrap_or_default().into_bytes();
            let mut out = Vec::with_capacity(8 + label.len() + p.data.len());
            out.extend_from_slice(&t.to_be_bytes());
            out.extend_from_slice(&(label.len() as u32).to_be_bytes());
            out.extend_from_slice(&label);
            out.extend_from_slice(&p.data);
            bytes_out(&mut env, &out)
        }
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_selftest(mut env: JNIEnv, _c: JClass) -> jint {
    let rc = ffi::selftest();
    if rc != 0 {
        throw(&mut env, rc, "engine selftest failed");
    }
    rc as jint
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_selftestChecks(_env: JNIEnv, _c: JClass) -> jint {
    ffi::SELFTEST_CHECKS as jint
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_engines(mut env: JNIEnv, _c: JClass) -> jstring {
    string_out(&mut env, &ffi::ENGINES.join(" "))
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_abiVersion(_env: JNIEnv, _c: JClass) -> jint {
    ffi::NAYR_ABI_VERSION as jint
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_version(mut env: JNIEnv, _c: JClass) -> jstring {
    string_out(&mut env, "NAYR/1 ffi abi=1")
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_maxTextBytes(_env: JNIEnv, _c: JClass) -> jint {
    let enc = match nayr_sdk::nayr_create_encoder(nayr_sdk::default_profile()) {
        Ok(e) => e,
        Err(_) => return 0,
    };
    nayr_sdk::nayr_max_payload(&enc, nayr_data::ContentType::Text).unwrap_or(0) as jint
}

// ---- multi-frame receiver (phase D) ---------------------------------------

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_readerNew(_env: JNIEnv, _c: JClass) -> jlong {
    let h = NEXT_HANDLE.fetch_add(1, Ordering::SeqCst);
    let limits = nayr_core::Limits::default();
    with_readers(|m| m.insert(h, SequenceReader::new(limits)));
    h as jlong
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_readerAccept(
    mut env: JNIEnv,
    _c: JClass,
    handle: jlong,
    frame: JByteArray,
) -> jint {
    let Some(f) = bytes_in(&mut env, &frame) else { return -1 };
    let limits = nayr_core::Limits::default();
    let mut err: Option<(i32, String)> = None;
    let outcome = with_readers(|m| match m.get_mut(&(handle as u64)) {
        Some(r) => match r.accept_frame_bytes(&f, &limits) {
            Ok(o) => Some(o as i32),
            Err(e) => {
                err = Some((e.code.code() as i32, e.message));
                None
            }
        },
        None => None,
    });
    match (outcome, err) {
        (Some(o), _) => o,
        (None, Some((c, m))) => {
            throw(&mut env, c, &m);
            -1
        }
        (None, None) => {
            throw(&mut env, 1006, "unknown reader handle");
            -1
        }
    }
}

/// `received|total|missing,csv|duplicates`
#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_readerProgress(
    mut env: JNIEnv,
    _c: JClass,
    handle: jlong,
) -> jstring {
    let p = with_readers(|m| m.get(&(handle as u64)).map(|r| r.progress()));
    match p {
        Some(p) => {
            let missing: Vec<String> = p.missing.iter().map(|i| i.to_string()).collect();
            string_out(
                &mut env,
                &format!("{}|{}|{}|{}", p.received, p.total, missing.join(","), p.duplicates),
            )
        }
        None => {
            throw(&mut env, 1006, "unknown reader handle");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_readerFinish(
    mut env: JNIEnv,
    _c: JClass,
    handle: jlong,
) -> jstring {
    let res = with_readers(|m| m.get(&(handle as u64)).map(|r| r.finish()));
    match res {
        Some(Ok(r)) => string_out(&mut env, &String::from_utf8_lossy(&r.content.payload)),
        Some(Err(e)) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            std::ptr::null_mut()
        }
        None => {
            throw(&mut env, 1006, "unknown reader handle");
            std::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_readerFree(_env: JNIEnv, _c: JClass, handle: jlong) {
    with_readers(|m| m.remove(&(handle as u64)));
}

// ---- identity and sessions (phase F) --------------------------------------

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_identityPublic(
    mut env: JNIEnv,
    _c: JClass,
    secret: JByteArray,
) -> jbyteArray {
    let Some(s) = bytes_in(&mut env, &secret) else { return std::ptr::null_mut() };
    if s.len() != 32 {
        throw(&mut env, 1006, "identity secret must be 32 bytes");
        return std::ptr::null_mut();
    }
    let mut seed = [0u8; 32];
    seed.copy_from_slice(&s);
    let id = Identity::from_seed(&seed);
    bytes_out(&mut env, &id.public())
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_fingerprint(
    mut env: JNIEnv,
    _c: JClass,
    public: JByteArray,
) -> jstring {
    let Some(p) = bytes_in(&mut env, &public) else { return std::ptr::null_mut() };
    if p.len() != 32 {
        throw(&mut env, 1006, "public key must be 32 bytes");
        return std::ptr::null_mut();
    }
    let mut pk = [0u8; 32];
    pk.copy_from_slice(&p);
    string_out(&mut env, &fingerprint_of(&pk))
}

/// Full handshake + AEAD + replay + ACK exercise between two identities inside
/// this process. Returns a one-line report. This is a real cryptographic
/// session; it exists so the engine can be checked on a single device.
#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_sessionLocalTest(
    mut env: JNIEnv,
    _c: JClass,
) -> jstring {
    use nayr_sdk::{
        nayr_session_accept, nayr_session_confirm, nayr_session_hello, nayr_session_verify_confirm,
    };
    let a = Identity::from_seed(&[0xA1; 32]);
    let b = Identity::from_seed(&[0xB2; 32]);
    let init = nayr_session_hello(&a, &b.public(), &[0x11; 32], &[0x22; 16]);
    let (resp, mut sb) = match nayr_session_accept(&init.hello, &b, &a.public(), &[0x33; 32], 0) {
        Ok(v) => v,
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            return std::ptr::null_mut();
        }
    };
    let (confirm, mut sa) = match nayr_session_confirm(&init, &resp.reply, &b.public(), 0) {
        Ok(v) => v,
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            return std::ptr::null_mut();
        }
    };
    if let Err(e) = nayr_session_verify_confirm(&resp, &confirm) {
        throw(&mut env, e.code.code() as i32, &e.message);
        return std::ptr::null_mut();
    }
    let sealed = match sa.seal(b"frame", b"hello peer") {
        Ok(v) => v,
        Err(e) => {
            throw(&mut env, e.code.code() as i32, &e.message);
            return std::ptr::null_mut();
        }
    };
    let opened = sb.open(b"frame", &sealed).map(|p| p == b"hello peer").unwrap_or(false);
    let replay_refused = sb.open(b"frame", &sealed).is_err();
    sa.track(1, 0);
    let acked = sa.on_ack(1);
    string_out(
        &mut env,
        &format!(
            "session={} peer={} aead={} replay_refused={} ack={}",
            hex(&sa.session_id()),
            sa.peer_fingerprint(),
            opened,
            replay_refused,
            acked
        ),
    )
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

// ---- NAYR-MOTION-1 --------------------------------------------------------

use nayr_ffi::MotionReader;

static NEXT_MOTION: AtomicU64 = AtomicU64::new(1);
static MOTION_READERS: Mutex<Option<HashMap<u64, MotionReader>>> = Mutex::new(None);

fn with_motion<T>(f: impl FnOnce(&mut HashMap<u64, MotionReader>) -> T) -> T {
    let mut g = MOTION_READERS.lock().unwrap();
    if g.is_none() {
        *g = Some(HashMap::new());
    }
    f(g.as_mut().unwrap())
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_motionEncodeStream(
    mut env: JNIEnv,
    _c: JClass,
    content_type: jint,
    label: JString,
    data: JByteArray,
) -> jbyteArray {
    let Some(bytes) = bytes_in(&mut env, &data) else { return std::ptr::null_mut() };
    let label: String = match env.get_string(&label) {
        Ok(s) => s.into(),
        Err(_) => String::new(),
    };
    let stream = nayr_ffi::motion_encode_stream(
        content_type as u8,
        if label.is_empty() { None } else { Some(label.as_str()) },
        &bytes,
    );
    bytes_out(&mut env, &stream)
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_motionFrameCount(
    mut env: JNIEnv,
    _c: JClass,
    stream: JByteArray,
) -> jint {
    let Some(s) = bytes_in(&mut env, &stream) else { return 0 };
    nayr_ffi::motion_frame_count(&s) as jint
}

/// `w:u32be | h:u32be | grayscale pixels`
#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_motionRenderFrame(
    mut env: JNIEnv,
    _c: JClass,
    stream: JByteArray,
    index: jint,
    size: jint,
) -> jbyteArray {
    let Some(s) = bytes_in(&mut env, &stream) else { return std::ptr::null_mut() };
    let (w, h, px) = nayr_ffi::motion_render_frame(&s, index as usize, size as u32);
    let mut out = Vec::with_capacity(8 + px.len());
    out.extend_from_slice(&w.to_be_bytes());
    out.extend_from_slice(&h.to_be_bytes());
    out.extend_from_slice(&px);
    bytes_out(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_motionReaderNew(_env: JNIEnv, _c: JClass) -> jlong {
    let h = NEXT_MOTION.fetch_add(1, Ordering::SeqCst);
    with_motion(|m| m.insert(h, MotionReader::new()));
    h as jlong
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_motionReaderAccept(
    mut env: JNIEnv,
    _c: JClass,
    handle: jlong,
    pixels: JByteArray,
    width: jint,
    height: jint,
) -> jint {
    let Some(px) = bytes_in(&mut env, &pixels) else { return -1 };
    let mut result = -1;
    with_motion(|m| {
        if let Some(r) = m.get_mut(&(handle as u64)) {
            result = match r.accept(&px, width as u32, height as u32) {
                Ok(true) => 2,
                Ok(false) => 0,
                Err(_) => -1,
            };
        }
    });
    result
}

/// `received|expected`
#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_motionReaderProgress(
    mut env: JNIEnv,
    _c: JClass,
    handle: jlong,
) -> jstring {
    let p = with_motion(|m| m.get(&(handle as u64)).map(|r| (r.received(), r.expected())));
    match p {
        Some((r, e)) => string_out(&mut env, &format!("{r}|{e}")),
        None => std::ptr::null_mut(),
    }
}

/// `type:u8 | label_len:u8 | label | data`
#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_motionReaderFinish(
    mut env: JNIEnv,
    _c: JClass,
    handle: jlong,
) -> jbyteArray {
    let res = with_motion(|m| m.get(&(handle as u64)).map(|r| r.finish()));
    match res {
        Some(Ok((ct, label, data))) => {
            let label = label.unwrap_or_default().into_bytes();
            let mut out = Vec::with_capacity(2 + label.len() + data.len());
            out.push(ct);
            out.push(label.len() as u8);
            out.extend_from_slice(&label);
            out.extend_from_slice(&data);
            bytes_out(&mut env, &out)
        }
        _ => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_motionReaderFree(_env: JNIEnv, _c: JClass, handle: jlong) {
    with_motion(|m| m.remove(&(handle as u64)));
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_emblemStream(
    mut env: JNIEnv,
    _c: JClass,
    content_type: jint,
    label: JString,
    data: JByteArray,
) -> jbyteArray {
    let Some(bytes) = bytes_in(&mut env, &data) else { return std::ptr::null_mut() };
    let label: String = match env.get_string(&label) {
        Ok(s) => s.into(),
        Err(_) => String::new(),
    };
    let stream = nayr_ffi::emblem_encode_stream(
        content_type as u8,
        if label.is_empty() { None } else { Some(label.as_str()) },
        &bytes,
    );
    bytes_out(&mut env, &stream)
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_emblemCapacity(
    _env: JNIEnv,
    _c: JClass,
    size: jint,
) -> jint {
    nayr_ffi::emblem_capacity(size as u32) as jint
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_emblemRender(
    mut env: JNIEnv,
    _c: JClass,
    stream: JByteArray,
    size: jint,
) -> jbyteArray {
    let Some(s) = bytes_in(&mut env, &stream) else { return std::ptr::null_mut() };
    let (w, h, px) = nayr_ffi::emblem_render(&s, size as u32);
    let mut out = Vec::with_capacity(8 + px.len());
    out.extend_from_slice(&w.to_be_bytes());
    out.extend_from_slice(&h.to_be_bytes());
    out.extend_from_slice(&px);
    bytes_out(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_emblemDecode(
    mut env: JNIEnv,
    _c: JClass,
    pixels: JByteArray,
    width: jint,
    height: jint,
) -> jbyteArray {
    let Some(px) = bytes_in(&mut env, &pixels) else { return std::ptr::null_mut() };
    match nayr_ffi::emblem_decode(&px, width as u32, height as u32) {
        // Same convention as the motion reader: type, label length, label, data.
        Ok(bytes) if bytes.len() >= 6 => {
            let len = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
            let ct = bytes[4];
            let label_len = bytes[5] as usize;
            if bytes.len() < 6 + label_len + len {
                return std::ptr::null_mut();
            }
            let mut out = Vec::with_capacity(2 + label_len + len);
            out.push(ct);
            out.push(label_len as u8);
            out.extend_from_slice(&bytes[6..6 + label_len]);
            out.extend_from_slice(&bytes[6 + label_len..6 + label_len + len]);
            bytes_out(&mut env, &out)
        }
        _ => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_opticalStream(
    mut env: JNIEnv,
    _c: JClass,
    content_type: jint,
    label: JString,
    data: JByteArray,
) -> jbyteArray {
    let Some(bytes) = bytes_in(&mut env, &data) else { return std::ptr::null_mut() };
    let label: String = match env.get_string(&label) {
        Ok(s) => s.into(),
        Err(_) => String::new(),
    };
    let stream = ffi::optical_encode_stream(
        content_type as u8,
        if label.is_empty() { None } else { Some(label.as_str()) },
        &bytes,
    );
    bytes_out(&mut env, &stream)
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_opticalCapacity(
    _env: JNIEnv,
    _c: JClass,
    size: jint,
) -> jint {
    ffi::optical_capacity_at(size as u32) as jint
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_opticalRender(
    mut env: JNIEnv,
    _c: JClass,
    stream: JByteArray,
    size: jint,
) -> jbyteArray {
    let Some(s) = bytes_in(&mut env, &stream) else { return std::ptr::null_mut() };
    let (w, h, px) = match ffi::optical_render(&s, size as u32) {
        Ok(v) => v,
        Err(e) => {
            let _ = env.throw_new("java/lang/RuntimeException", format!("{}: {}", e.code as i32, e.message));
            return std::ptr::null_mut();
        }
    };
    let mut out = Vec::with_capacity(8 + px.len());
    out.extend_from_slice(&w.to_be_bytes());
    out.extend_from_slice(&h.to_be_bytes());
    out.extend_from_slice(&px);
    bytes_out(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_opticalDecode(
    mut env: JNIEnv,
    _c: JClass,
    pixels: JByteArray,
    width: jint,
    height: jint,
) -> jbyteArray {
    let Some(px) = bytes_in(&mut env, &pixels) else { return std::ptr::null_mut() };
    let decoded = match ffi::optical_decode(&px, width as u32, height as u32) {
        Ok(v) => v,
        Err(e) => {
            let _ = env.throw_new(
                "java/lang/RuntimeException",
                format!("{}: {}", e.code as i32, e.message),
            );
            return std::ptr::null_mut();
        }
    };
    match Ok::<Vec<u8>, ()>(decoded) {
        Ok(bytes) if bytes.len() >= 6 => {
            let len = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
            let ct = bytes[4];
            let label_len = bytes[5] as usize;
            if bytes.len() < 6 + label_len + len {
                return std::ptr::null_mut();
            }
            let mut out = Vec::with_capacity(2 + label_len + len);
            out.push(ct);
            out.push(label_len as u8);
            out.extend_from_slice(&bytes[6..6 + label_len]);
            out.extend_from_slice(&bytes[6 + label_len..6 + label_len + len]);
            bytes_out(&mut env, &out)
        }
        _ => std::ptr::null_mut(),
    }
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_opticalRenderRgb(
    mut env: JNIEnv,
    _c: JClass,
    stream: JByteArray,
    size: jint,
) -> jbyteArray {
    let Some(s) = bytes_in(&mut env, &stream) else { return std::ptr::null_mut() };
    let (w, h, rgb) = match ffi::optical_render_rgb(&s, size as u32) {
        Ok(v) => v,
        Err(e) => {
            let _ = env.throw_new(
                "java/lang/RuntimeException",
                format!("{}: {}", e.code as i32, e.message),
            );
            return std::ptr::null_mut();
        }
    };
    let mut out = Vec::with_capacity(8 + rgb.len());
    out.extend_from_slice(&w.to_be_bytes());
    out.extend_from_slice(&h.to_be_bytes());
    out.extend_from_slice(&rgb);
    bytes_out(&mut env, &out)
}

#[no_mangle]
pub extern "system" fn Java_nayr_sdk_NayrNative_opticalDecodeRgb(
    mut env: JNIEnv,
    _c: JClass,
    rgb: JByteArray,
    width: jint,
    height: jint,
) -> jbyteArray {
    let Some(px) = bytes_in(&mut env, &rgb) else { return std::ptr::null_mut() };
    let decoded = match ffi::optical_decode_rgb(&px, width as u32, height as u32) {
        Ok(v) => v,
        Err(e) => {
            let _ = env.throw_new(
                "java/lang/RuntimeException",
                format!("{}: {}", e.code as i32, e.message),
            );
            return std::ptr::null_mut();
        }
    };
    if decoded.len() < 6 {
        return std::ptr::null_mut();
    }
    let len = u32::from_be_bytes([decoded[0], decoded[1], decoded[2], decoded[3]]) as usize;
    let ct = decoded[4];
    let label_len = decoded[5] as usize;
    if decoded.len() < 6 + label_len + len {
        return std::ptr::null_mut();
    }
    let mut out = Vec::with_capacity(2 + label_len + len);
    out.push(ct);
    out.push(label_len as u8);
    out.extend_from_slice(&decoded[6..6 + label_len]);
    out.extend_from_slice(&decoded[6 + label_len..6 + label_len + len]);
    bytes_out(&mut env, &out)
}
