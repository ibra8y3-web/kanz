//! Authenticated, forward-secret sessions between two NAYR nodes.
//!
//! The wire protocol is deliberately small so it fits in a handful of optical
//! frames:
//!
//! ```text
//! initiator                                  responder
//! HELLO   = eph_pub(32) || static_pub(32) || salt(16)      (80 bytes)
//!                                            REPLY = eph_pub(32) || tag_r(32)   (64 bytes)
//! CONFIRM = tag_i(32)                                       (32 bytes)
//! ```
//!
//! Keys come from three X25519 exchanges (static-static, ephemeral-static in
//! both directions, ephemeral-ephemeral) mixed through HKDF-SHA256. Two
//! independent ChaCha20-Poly1305 keys are derived, one per direction, so a
//! nonce counter is never shared between senders. The two tags prove key
//! possession, which is what lets each side verify the other's identity: a peer
//! that cannot produce the tag does not hold the static secret behind the
//! public key the user scanned.
//!
//! Frames are sealed with the direction key, a per-direction 64-bit counter and
//! associated data that binds session id, direction and sequence number. The
//! receiving side keeps a 64-entry sliding window, so replays and duplicates are
//! refused while reordering inside the window is accepted.

use crate::chacha::{aead_open, aead_seal};
use crate::hmac::{hkdf_expand, hkdf_extract, hmac_sha256};
use crate::x25519::{public_key, x25519};
use nayr_core::ErrorCode;
use std::collections::BTreeMap;
use std::fmt;

pub const PUB_LEN: usize = 32;
pub const SALT_LEN: usize = 16;
pub const TAG_LEN: usize = 32;
pub const HELLO_LEN: usize = PUB_LEN + PUB_LEN + SALT_LEN;
pub const REPLY_LEN: usize = PUB_LEN + TAG_LEN;
pub const CONFIRM_LEN: usize = TAG_LEN;
pub const AEAD_TAG_LEN: usize = 16;

/// Why a security operation was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecurityError {
    /// The peer presented a static public key that is not the expected one.
    IdentityMismatch,
    /// A handshake message had the wrong length or an invalid point.
    BadHandshake,
    /// The authentication tag did not verify.
    AuthFailed,
    /// A frame arrived whose sequence number was already accepted (replay).
    Replay,
    /// A frame's sequence number fell outside the replay window.
    OutOfWindow,
    /// The counter space for one direction is exhausted.
    KeyExhausted,
}

impl SecurityError {
    pub fn code(self) -> ErrorCode {
        match self {
            SecurityError::IdentityMismatch => ErrorCode::SessionMismatch,
            SecurityError::BadHandshake => ErrorCode::InvalidArgument,
            SecurityError::AuthFailed => ErrorCode::SessionMismatch,
            SecurityError::Replay | SecurityError::OutOfWindow => ErrorCode::SequenceMismatch,
            SecurityError::KeyExhausted => ErrorCode::LimitExceeded,
        }
    }
}

impl fmt::Display for SecurityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            SecurityError::IdentityMismatch => "peer identity does not match the expected key",
            SecurityError::BadHandshake => "malformed handshake message",
            SecurityError::AuthFailed => "authentication tag did not verify",
            SecurityError::Replay => "replayed frame rejected",
            SecurityError::OutOfWindow => "frame sequence outside replay window",
            SecurityError::KeyExhausted => "session key counter exhausted",
        };
        f.write_str(s)
    }
}

/// A long-term X25519 identity. The public half is what a user shares (as a
/// fingerprint) and what the peer checks during the handshake.
#[derive(Clone)]
pub struct Identity {
    secret: [u8; 32],
    public: [u8; 32],
}

impl Identity {
    /// Deterministic identity from a seed. Production callers pass bytes from
    /// the platform RNG; tests use a fixed seed.
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let secret = x25519_clamp(seed);
        let public = public_key(&secret);
        Identity { secret, public }
    }

    pub fn public(&self) -> [u8; PUB_LEN] {
        self.public
    }

    pub fn secret(&self) -> &[u8; 32] {
        &self.secret
    }

    /// Short human-checkable fingerprint: 4 groups of 4 uppercase hex digits.
    /// Two users compare this out of band (or scan it) before trusting a key.
    pub fn fingerprint(&self) -> String {
        fingerprint_of(&self.public)
    }
}

/// The fingerprint a user sees for a peer's public key.
pub fn fingerprint_of(public: &[u8; PUB_LEN]) -> String {
    let d = hmac_sha256(b"nayr-fingerprint-v1", public);
    let mut out = String::new();
    for (i, b) in d[..8].iter().enumerate() {
        if i > 0 && i % 2 == 0 {
            out.push('-');
        }
        out.push_str(&format!("{:02X}", b));
    }
    out
}

fn x25519_clamp(seed: &[u8; 32]) -> [u8; 32] {
    let mut k = *seed;
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
    k
}

/// The four keys a completed handshake produces.
#[derive(Clone)]
pub struct SessionKeys {
    pub session_id: [u8; 8],
    pub k_i2r: [u8; 32],
    pub k_r2i: [u8; 32],
    pub tag_i: [u8; 32],
    pub tag_r: [u8; 32],
}

/// Which side of the handshake this node is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Initiator,
    Responder,
}

struct DeriveInput<'a> {
    salt: &'a [u8; SALT_LEN],
    hello: &'a [u8],
    reply_eph: &'a [u8; PUB_LEN],
    i_static: &'a [u8; PUB_LEN],
    r_static: &'a [u8; PUB_LEN],
    ss_i_static_r_eph: &'a [u8; 32],
    ss_i_eph_r_static: &'a [u8; 32],
    ss_eph_eph: &'a [u8; 32],
}

fn derive(inp: DeriveInput<'_>) -> SessionKeys {
    let mut ikm = Vec::with_capacity(96);
    ikm.extend_from_slice(inp.ss_i_static_r_eph);
    ikm.extend_from_slice(inp.ss_i_eph_r_static);
    ikm.extend_from_slice(inp.ss_eph_eph);
    let prk = hkdf_extract(inp.salt, &ikm);

    let mut sid_in = Vec::with_capacity(96);
    sid_in.extend_from_slice(inp.hello);
    sid_in.extend_from_slice(inp.reply_eph);
    let sid_full = hkdf_expand(&prk, &[b"nayr-session-id".as_slice(), &sid_in].concat(), 32);
    let mut session_id = [0u8; 8];
    session_id.copy_from_slice(&sid_full[..8]);

    let k_i2r = key(&prk, b"nayr-key-i2r", &session_id);
    let k_r2i = key(&prk, b"nayr-key-r2i", &session_id);
    let tag_i = key(&prk, b"nayr-tag-i", &session_id);
    let tag_r = key(&prk, b"nayr-tag-r", &session_id);
    SessionKeys { session_id, k_i2r, k_r2i, tag_i, tag_r }
}

fn key(prk: &[u8; 32], label: &[u8], session_id: &[u8; 8]) -> [u8; 32] {
    let info = [label, b"-v1" as &[u8], session_id].concat();
    let mut k = [0u8; 32];
    k.copy_from_slice(&hkdf_expand(prk, &info, 32));
    k
}

/// The transcript both sides authenticate with their tags.
fn transcript(hello: &[u8], reply_eph: &[u8; PUB_LEN]) -> Vec<u8> {
    let mut t = Vec::with_capacity(hello.len() + PUB_LEN + 16);
    t.extend_from_slice(b"nayr-confirm-v1");
    t.extend_from_slice(hello);
    t.extend_from_slice(reply_eph);
    t
}

/// Initiator's first message plus the state needed to finish the handshake.
pub struct Initiation {
    pub hello: Vec<u8>,
    pub eph_secret: [u8; 32],
    pub salt: [u8; SALT_LEN],
    peer_static: [u8; PUB_LEN],
    local_static: [u8; PUB_LEN],
    local_static_secret: [u8; 32],
    eph_public: [u8; PUB_LEN],
}

/// Start a handshake. `eph_secret` must be fresh random bytes from the platform
/// RNG; `salt` likewise. `peer_static` is the public key the user trusts.
pub fn handshake_initiate(
    local: &Identity,
    peer_static: &[u8; PUB_LEN],
    eph_secret: &[u8; 32],
    salt: &[u8; SALT_LEN],
) -> Initiation {
    let eph_secret = x25519_clamp(eph_secret);
    let eph_public = public_key(&eph_secret);
    let mut hello = Vec::with_capacity(HELLO_LEN);
    hello.extend_from_slice(&eph_public);
    hello.extend_from_slice(&local.public());
    hello.extend_from_slice(salt);
    Initiation {
        hello,
        eph_secret,
        salt: *salt,
        peer_static: *peer_static,
        local_static: local.public(),
        local_static_secret: *local.secret(),
        eph_public,
    }
}

/// Responder's answer plus the keys it derived.
pub struct Response {
    pub reply: Vec<u8>,
    pub keys: SessionKeys,
    hello: Vec<u8>,
    eph_public: [u8; PUB_LEN],
}

/// Handle a HELLO and produce the REPLY. Fails if the initiator's static key is
/// not the one this node expects to talk to.
pub fn handshake_respond(
    local: &Identity,
    expected_peer_static: &[u8; PUB_LEN],
    eph_secret: &[u8; 32],
    hello: &[u8],
) -> Result<Response, SecurityError> {
    if hello.len() != HELLO_LEN {
        return Err(SecurityError::BadHandshake);
    }
    let mut i_eph = [0u8; PUB_LEN];
    i_eph.copy_from_slice(&hello[..PUB_LEN]);
    let mut i_static = [0u8; PUB_LEN];
    i_static.copy_from_slice(&hello[PUB_LEN..PUB_LEN * 2]);
    let mut salt = [0u8; SALT_LEN];
    salt.copy_from_slice(&hello[PUB_LEN * 2..]);

    if &i_static != expected_peer_static {
        return Err(SecurityError::IdentityMismatch);
    }
    if is_low_order(&i_eph) || is_low_order(&i_static) {
        return Err(SecurityError::BadHandshake);
    }

    let eph_secret = x25519_clamp(eph_secret);
    let r_eph = public_key(&eph_secret);
    let ss_i_static_r_eph = x25519(&eph_secret, &i_static);
    let ss_i_eph_r_static = x25519(&local.secret, &i_eph);
    let ss_eph_eph = x25519(&eph_secret, &i_eph);

    let keys = derive(DeriveInput {
        salt: &salt,
        hello,
        reply_eph: &r_eph,
        i_static: &i_static,
        r_static: &local.public(),
        ss_i_static_r_eph: &ss_i_static_r_eph,
        ss_i_eph_r_static: &ss_i_eph_r_static,
        ss_eph_eph: &ss_eph_eph,
    });

    let tag = hmac_sha256(&keys.tag_r, &transcript(hello, &r_eph));
    let mut reply = Vec::with_capacity(REPLY_LEN);
    reply.extend_from_slice(&r_eph);
    reply.extend_from_slice(&tag);

    Ok(Response { reply, keys, hello: hello.to_vec(), eph_public: r_eph })
}

/// Verify the responder's REPLY, derive the same keys, and produce the CONFIRM
/// message the responder must see.
pub fn handshake_finish(
    init: &Initiation,
    reply: &[u8],
) -> Result<(SessionKeys, Vec<u8>), SecurityError> {
    if reply.len() != REPLY_LEN {
        return Err(SecurityError::BadHandshake);
    }
    let mut r_eph = [0u8; PUB_LEN];
    r_eph.copy_from_slice(&reply[..PUB_LEN]);
    let tag = &reply[PUB_LEN..];
    if is_low_order(&r_eph) {
        return Err(SecurityError::BadHandshake);
    }

    let ss_i_static_r_eph = x25519(&init.local_static_secret, &r_eph);
    let ss_i_eph_r_static = x25519(&init.eph_secret, &init.peer_static);
    let ss_eph_eph = x25519(&init.eph_secret, &r_eph);

    let keys = derive(DeriveInput {
        salt: &init.salt,
        hello: &init.hello,
        reply_eph: &r_eph,
        i_static: &init.local_static,
        r_static: &init.peer_static,
        ss_i_static_r_eph: &ss_i_static_r_eph,
        ss_i_eph_r_static: &ss_i_eph_r_static,
        ss_eph_eph: &ss_eph_eph,
    });

    let expected = hmac_sha256(&keys.tag_r, &transcript(&init.hello, &r_eph));
    if !ct_eq(&expected, tag) {
        return Err(SecurityError::AuthFailed);
    }
    let confirm = hmac_sha256(&keys.tag_i, &transcript(&init.hello, &r_eph)).to_vec();
    let _ = init.eph_public;
    Ok((keys, confirm))
}

/// Check the initiator's CONFIRM. Only after this does the responder know the
/// initiator really holds the static secret it claimed.
pub fn handshake_accept_confirm(
    resp: &Response,
    confirm: &[u8],
) -> Result<(), SecurityError> {
    if confirm.len() != CONFIRM_LEN {
        return Err(SecurityError::BadHandshake);
    }
    let expected = hmac_sha256(&resp.keys.tag_i, &transcript(&resp.hello, &resp.eph_public));
    if !ct_eq(&expected, confirm) {
        return Err(SecurityError::AuthFailed);
    }
    Ok(())
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut d = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        d |= x ^ y;
    }
    d == 0
}

fn is_low_order(p: &[u8; PUB_LEN]) -> bool {
    // All-zero output is what X25519 returns for a low-order input.
    p.iter().all(|b| *b == 0)
}

/// Sliding-window replay protection (64 frames deep).
#[derive(Clone)]
pub struct ReplayWindow {
    highest: u64,
    bitmap: u64,
    started: bool,
}

impl Default for ReplayWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplayWindow {
    pub fn new() -> Self {
        ReplayWindow { highest: 0, bitmap: 0, started: false }
    }

    /// Accept `seq` once. Duplicates and frames older than the window fail.
    pub fn accept(&mut self, seq: u64) -> Result<(), SecurityError> {
        if !self.started {
            self.started = true;
            self.highest = seq;
            self.bitmap = 1;
            return Ok(());
        }
        if seq > self.highest {
            let shift = seq - self.highest;
            if shift >= 64 {
                self.bitmap = 1;
            } else {
                self.bitmap = (self.bitmap << shift) | 1;
            }
            self.highest = seq;
            return Ok(());
        }
        let back = self.highest - seq;
        if back >= 64 {
            return Err(SecurityError::OutOfWindow);
        }
        let bit = 1u64 << back;
        if self.bitmap & bit != 0 {
            return Err(SecurityError::Replay);
        }
        self.bitmap |= bit;
        Ok(())
    }
}

fn nonce_for(counter: u64) -> [u8; 12] {
    let mut n = [0u8; 12];
    n[4..].copy_from_slice(&counter.to_le_bytes());
    n
}

fn frame_aad(session_id: &[u8; 8], dir: u8, seq: u64, extra: &[u8]) -> Vec<u8> {
    let mut a = Vec::with_capacity(17 + extra.len());
    a.extend_from_slice(session_id);
    a.push(dir);
    a.extend_from_slice(&seq.to_le_bytes());
    a.extend_from_slice(extra);
    a
}

/// An established session. One object per direction of use; each side owns its
/// own send counter and receive window.
pub struct SecureSession {
    keys: SessionKeys,
    role: Role,
    send_counter: u64,
    window: ReplayWindow,
}

impl SecureSession {
    pub fn new(keys: SessionKeys, role: Role) -> Self {
        SecureSession { keys, role, send_counter: 0, window: ReplayWindow::new() }
    }

    pub fn session_id(&self) -> [u8; 8] {
        self.keys.session_id
    }

    pub fn role(&self) -> Role {
        self.role
    }

    fn send_key(&self) -> &[u8; 32] {
        match self.role {
            Role::Initiator => &self.keys.k_i2r,
            Role::Responder => &self.keys.k_r2i,
        }
    }

    fn recv_key(&self) -> &[u8; 32] {
        match self.role {
            Role::Initiator => &self.keys.k_r2i,
            Role::Responder => &self.keys.k_i2r,
        }
    }

    fn send_dir(&self) -> u8 {
        match self.role {
            Role::Initiator => 0,
            Role::Responder => 1,
        }
    }

    /// Seal one payload. `aad` is bound to the ciphertext but not encrypted; pass
    /// the frame header so a frame cannot be moved to another slot.
    pub fn seal(&mut self, aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, SecurityError> {
        if self.send_counter == u64::MAX {
            return Err(SecurityError::KeyExhausted);
        }
        let seq = self.send_counter;
        self.send_counter += 1;
        let nonce = nonce_for(seq);
        let a = frame_aad(&self.keys.session_id, self.send_dir(), seq, aad);
        let mut out = seq.to_le_bytes().to_vec();
        out.extend_from_slice(&aead_seal(self.send_key(), &nonce, &a, plaintext));
        Ok(out)
    }

    /// Open a sealed payload. `seq` must be the sequence number the sender put in
    /// front of the ciphertext.
    pub fn open(&mut self, aad: &[u8], sealed: &[u8]) -> Result<Vec<u8>, SecurityError> {
        if sealed.len() < 8 + AEAD_TAG_LEN {
            return Err(SecurityError::BadHandshake);
        }
        let mut seq_b = [0u8; 8];
        seq_b.copy_from_slice(&sealed[..8]);
        let seq = u64::from_le_bytes(seq_b);
        let a = frame_aad(&self.keys.session_id, 1 - self.send_dir(), seq, aad);
        let nonce = nonce_for(seq);
        let pt = aead_open(self.recv_key(), &nonce, &a, &sealed[8..])
            .ok_or(SecurityError::AuthFailed)?;
        // Only consume window state once the frame authenticates.
        self.window.accept(seq)?;
        Ok(pt)
    }
}

/// One frame waiting for the peer to acknowledge it.
#[derive(Debug, Clone, Copy)]
pub struct Outstanding {
    pub seq: u32,
    pub first_sent_ms: u64,
    pub last_sent_ms: u64,
    pub attempts: u8,
}

/// ACK / NACK / RETRY bookkeeping for one direction of a transfer.
///
/// The peer answers with ACK (received and verified), NACK (received but could
/// not be decoded) or RETRY (lost the whole batch, send everything again). Frames
/// that stay unacknowledged past the timeout are returned by [`due`] so the
/// caller can retransmit them; a frame that exceeds the attempt cap is reported
/// as failed instead of retried forever.
#[derive(Debug, Clone)]
pub struct AckState {
    outstanding: BTreeMap<u32, Outstanding>,
    pub timeout_ms: u64,
    pub max_attempts: u8,
}

impl AckState {
    pub fn new(timeout_ms: u64, max_attempts: u8) -> Self {
        AckState { outstanding: BTreeMap::new(), timeout_ms, max_attempts }
    }

    pub fn track(&mut self, seq: u32, now_ms: u64) {
        self.outstanding
            .entry(seq)
            .or_insert(Outstanding { seq, first_sent_ms: now_ms, last_sent_ms: now_ms, attempts: 1 });
    }

    pub fn len(&self) -> usize {
        self.outstanding.len()
    }

    pub fn is_empty(&self) -> bool {
        self.outstanding.is_empty()
    }

    pub fn pending(&self) -> Vec<u32> {
        self.outstanding.keys().copied().collect()
    }

    /// An ACK removes the frame. Returns false when it was not outstanding.
    pub fn on_ack(&mut self, seq: u32) -> bool {
        self.outstanding.remove(&seq).is_some()
    }

    /// A NACK means "received but unusable": resend that frame now.
    pub fn on_nack(&mut self, seq: u32, now_ms: u64) -> bool {
        match self.outstanding.get_mut(&seq) {
            Some(o) => {
                o.last_sent_ms = now_ms;
                o.attempts = o.attempts.saturating_add(1);
                true
            }
            None => false,
        }
    }

    /// A RETRY asks for everything still outstanding to be sent again.
    pub fn on_retry(&mut self, now_ms: u64) -> Vec<u32> {
        let seqs: Vec<u32> = self.outstanding.keys().copied().collect();
        for seq in &seqs {
            if let Some(o) = self.outstanding.get_mut(seq) {
                o.last_sent_ms = now_ms;
                o.attempts = o.attempts.saturating_add(1);
            }
        }
        seqs
    }

    /// Frames whose timeout has elapsed. They are marked as resent, so a caller
    /// that follows the return value keeps the attempt count honest.
    pub fn due(&mut self, now_ms: u64) -> Vec<u32> {
        let timeout = self.timeout_ms;
        let mut out = Vec::new();
        for o in self.outstanding.values_mut() {
            if now_ms.saturating_sub(o.last_sent_ms) >= timeout {
                o.last_sent_ms = now_ms;
                o.attempts = o.attempts.saturating_add(1);
                out.push(o.seq);
            }
        }
        out
    }

    /// Frames that used up their attempts and must be reported as lost.
    pub fn exhausted(&mut self) -> Vec<u32> {
        let cap = self.max_attempts;
        let dead: Vec<u32> = self
            .outstanding
            .values()
            .filter(|o| o.attempts >= cap)
            .map(|o| o.seq)
            .collect();
        for seq in &dead {
            self.outstanding.remove(seq);
        }
        dead
    }

    pub fn attempts(&self, seq: u32) -> Option<u8> {
        self.outstanding.get(&seq).map(|o| o.attempts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (Identity, Identity) {
        (
            Identity::from_seed(&[7u8; 32]),
            Identity::from_seed(&[9u8; 32]),
        )
    }

    #[test]
    fn handshake_derives_matching_keys_and_verifies_both_sides() {
        let (a, b) = pair();
        let init = handshake_initiate(&a, &b.public(), &[1u8; 32], &[2u8; SALT_LEN]);
        let resp = handshake_respond(&b, &a.public(), &[3u8; 32], &init.hello).unwrap();
        let (ka, confirm) = handshake_finish(&init, &resp.reply).unwrap();
        handshake_accept_confirm(&resp, &confirm).unwrap();
        assert_eq!(ka.session_id, resp.keys.session_id);
        assert_eq!(ka.k_i2r, resp.keys.k_i2r);
        assert_eq!(ka.k_r2i, resp.keys.k_r2i);
    }

    #[test]
    fn wrong_identity_is_refused() {
        let (a, b) = pair();
        let stranger = Identity::from_seed(&[11u8; 32]);
        let init = handshake_initiate(&a, &b.public(), &[1u8; 32], &[2u8; SALT_LEN]);
        match handshake_respond(&b, &stranger.public(), &[3u8; 32], &init.hello) {
            Err(SecurityError::IdentityMismatch) => {}
            Err(other) => panic!("expected identity mismatch, got {other:?}"),
            Ok(_) => panic!("a stranger's key was accepted"),
        }
    }

    #[test]
    fn tampered_reply_is_refused() {
        let (a, b) = pair();
        let init = handshake_initiate(&a, &b.public(), &[1u8; 32], &[2u8; SALT_LEN]);
        let resp = handshake_respond(&b, &a.public(), &[3u8; 32], &init.hello).unwrap();
        let mut bad = resp.reply.clone();
        bad[40] ^= 1;
        match handshake_finish(&init, &bad) {
            Err(SecurityError::AuthFailed) => {}
            Err(other) => panic!("expected auth failure, got {other:?}"),
            Ok(_) => panic!("a tampered reply was accepted"),
        }
    }

    #[test]
    fn session_seals_opens_and_rejects_replay() {
        let (a, b) = pair();
        let init = handshake_initiate(&a, &b.public(), &[1u8; 32], &[2u8; SALT_LEN]);
        let resp = handshake_respond(&b, &a.public(), &[3u8; 32], &init.hello).unwrap();
        let (ka, confirm) = handshake_finish(&init, &resp.reply).unwrap();
        handshake_accept_confirm(&resp, &confirm).unwrap();

        let mut ia = SecureSession::new(ka, Role::Initiator);
        let mut rb = SecureSession::new(resp.keys.clone(), Role::Responder);
        let sealed = ia.seal(b"hdr", b"hello world").unwrap();
        assert_eq!(rb.open(b"hdr", &sealed).unwrap(), b"hello world");
        assert_eq!(rb.open(b"hdr", &sealed).unwrap_err(), SecurityError::Replay);
        // A frame moved to different associated data must not open.
        let sealed2 = ia.seal(b"hdr", b"second").unwrap();
        assert_eq!(rb.open(b"other", &sealed2).unwrap_err(), SecurityError::AuthFailed);
    }

    #[test]
    fn replay_window_accepts_reordering_and_refuses_old_frames() {
        let mut w = ReplayWindow::new();
        for seq in [0u64, 2, 1, 5, 3, 4] {
            w.accept(seq).unwrap();
        }
        assert_eq!(w.accept(2).unwrap_err(), SecurityError::Replay);
        w.accept(100).unwrap();
        assert_eq!(w.accept(1).unwrap_err(), SecurityError::OutOfWindow);
    }

    #[test]
    fn ack_state_tracks_timeouts_retries_and_exhaustion() {
        let mut s = AckState::new(100, 3);
        s.track(1, 0);
        s.track(2, 0);
        assert_eq!(s.due(50), Vec::<u32>::new());
        assert_eq!(s.due(100), vec![1, 2]);
        assert!(s.on_ack(1));
        assert!(!s.on_ack(1));
        assert_eq!(s.on_retry(110), vec![2]);
        assert_eq!(s.due(210), vec![2]);
        assert_eq!(s.exhausted(), vec![2]);
        assert!(s.is_empty());
    }
}
