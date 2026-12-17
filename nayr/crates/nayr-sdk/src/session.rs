//! Phase F on top of the security engine: authenticated interactive sessions
//! with identity verification, ACK/NACK/RETRY bookkeeping and replay refusal.
//!
//! A session is a pair of [`SecureSession`] halves (one per node) plus the
//! transfer bookkeeping both sides need. The handshake is three short messages,
//! small enough to travel in NAYR frames: HELLO (80 bytes), REPLY (64 bytes),
//! CONFIRM (32 bytes). Each side ends up with proof that the other holds the
//! static secret behind the public key the user verified.

use nayr_core::{err, ErrorCode, NayrResult};
use nayr_security::{
    fingerprint_of, handshake_accept_confirm, handshake_finish, handshake_initiate,
    handshake_respond, AckState, Identity, Initiation, Response, Role, SecureSession,
    SecurityError, SessionKeys,
};

fn map(e: SecurityError) -> nayr_core::NayrError {
    nayr_core::NayrError::new(e.code(), e.to_string())
}

/// One end of an established session.
pub struct NayrSession {
    secure: SecureSession,
    acks: AckState,
    peer_fingerprint: String,
    opened_at_ms: u64,
    frames_sent: u64,
    frames_received: u64,
    closed: bool,
}

impl NayrSession {
    fn new(keys: SessionKeys, role: Role, peer_public: &[u8; 32], now_ms: u64) -> Self {
        NayrSession {
            secure: SecureSession::new(keys, role),
            acks: AckState::new(500, 6),
            peer_fingerprint: fingerprint_of(peer_public),
            opened_at_ms: now_ms,
            frames_sent: 0,
            frames_received: 0,
            closed: false,
        }
    }

    pub fn session_id(&self) -> [u8; 8] {
        self.secure.session_id()
    }

    pub fn role(&self) -> Role {
        self.secure.role()
    }

    /// The fingerprint of the peer's verified identity, for the UI to show next
    /// to the conversation.
    pub fn peer_fingerprint(&self) -> &str {
        &self.peer_fingerprint
    }

    pub fn opened_at_ms(&self) -> u64 {
        self.opened_at_ms
    }

    pub fn frames_sent(&self) -> u64 {
        self.frames_sent
    }

    pub fn frames_received(&self) -> u64 {
        self.frames_received
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Encrypt one payload. `aad` binds the ciphertext to its frame header.
    pub fn seal(&mut self, aad: &[u8], plaintext: &[u8]) -> NayrResult<Vec<u8>> {
        if self.closed {
            return err(ErrorCode::SessionMismatch, "session is closed");
        }
        let out = self.secure.seal(aad, plaintext).map_err(map)?;
        self.frames_sent += 1;
        Ok(out)
    }

    /// Decrypt and verify one payload. Replays and duplicates are refused.
    pub fn open(&mut self, aad: &[u8], sealed: &[u8]) -> NayrResult<Vec<u8>> {
        if self.closed {
            return err(ErrorCode::SessionMismatch, "session is closed");
        }
        let pt = self.secure.open(aad, sealed).map_err(map)?;
        self.frames_received += 1;
        Ok(pt)
    }

    /// Remember a frame we sent and are waiting to see acknowledged.
    pub fn track(&mut self, seq: u32, now_ms: u64) {
        self.acks.track(seq, now_ms);
    }

    pub fn on_ack(&mut self, seq: u32) -> bool {
        self.acks.on_ack(seq)
    }

    pub fn on_nack(&mut self, seq: u32, now_ms: u64) -> bool {
        self.acks.on_nack(seq, now_ms)
    }

    pub fn on_retry(&mut self, now_ms: u64) -> Vec<u32> {
        self.acks.on_retry(now_ms)
    }

    /// Frames that timed out and must be sent again.
    pub fn due(&mut self, now_ms: u64) -> Vec<u32> {
        self.acks.due(now_ms)
    }

    /// Frames that used up their attempts; report them to the user as lost.
    pub fn exhausted(&mut self) -> Vec<u32> {
        self.acks.exhausted()
    }

    pub fn outstanding(&self) -> Vec<u32> {
        self.acks.pending()
    }

    pub fn close(&mut self) {
        self.closed = true;
    }
}

/// Initiator step 1: build the HELLO for a peer whose key the user verified.
pub fn nayr_session_hello(
    local: &Identity,
    peer_public: &[u8; 32],
    ephemeral_secret: &[u8; 32],
    salt: &[u8; 16],
) -> Initiation {
    handshake_initiate(local, peer_public, ephemeral_secret, salt)
}

/// Responder step 1: check the initiator's identity and answer with REPLY.
pub fn nayr_session_accept(
    hello: &[u8],
    local: &Identity,
    expected_peer_public: &[u8; 32],
    ephemeral_secret: &[u8; 32],
    now_ms: u64,
) -> NayrResult<(Response, NayrSession)> {
    let resp = handshake_respond(local, expected_peer_public, ephemeral_secret, hello).map_err(map)?;
    let session = NayrSession::new(resp.keys.clone(), Role::Responder, expected_peer_public, now_ms);
    Ok((resp, session))
}

/// Initiator step 2: verify the REPLY and produce the CONFIRM to send back.
pub fn nayr_session_confirm(
    init: &Initiation,
    reply: &[u8],
    peer_public: &[u8; 32],
    now_ms: u64,
) -> NayrResult<(Vec<u8>, NayrSession)> {
    let (keys, confirm) = handshake_finish(init, reply).map_err(map)?;
    let session = NayrSession::new(keys, Role::Initiator, peer_public, now_ms);
    Ok((confirm, session))
}

/// Responder step 2: the initiator proved it holds the static secret. After this
/// both sides know who they are talking to.
pub fn nayr_session_verify_confirm(resp: &Response, confirm: &[u8]) -> NayrResult<()> {
    handshake_accept_confirm(resp, confirm).map_err(map)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids() -> (Identity, Identity) {
        (Identity::from_seed(&[21u8; 32]), Identity::from_seed(&[42u8; 32]))
    }

    #[test]
    fn two_nodes_establish_a_session_and_talk_both_ways() {
        let (alice, bob) = ids();
        let init = nayr_session_hello(&alice, &bob.public(), &[5u8; 32], &[6u8; 16]);
        let (resp, mut bob_s) =
            nayr_session_accept(&init.hello, &bob, &alice.public(), &[7u8; 32], 1_000).unwrap();
        let (confirm, mut alice_s) =
            nayr_session_confirm(&init, &resp.reply, &bob.public(), 1_001).unwrap();
        nayr_session_verify_confirm(&resp, &confirm).unwrap();

        assert_eq!(alice_s.session_id(), bob_s.session_id());
        assert_eq!(alice_s.peer_fingerprint(), fingerprint_of(&bob.public()));
        assert_eq!(bob_s.peer_fingerprint(), fingerprint_of(&alice.public()));

        let sealed = alice_s.seal(b"frame-1", b"hello bob").unwrap();
        assert_eq!(bob_s.open(b"frame-1", &sealed).unwrap(), b"hello bob");
        let back = bob_s.seal(b"frame-1", b"hi alice").unwrap();
        assert_eq!(alice_s.open(b"frame-1", &back).unwrap(), b"hi alice");
        assert_eq!(alice_s.frames_sent(), 1);
        assert_eq!(bob_s.frames_received(), 1);
    }

    #[test]
    fn a_third_party_cannot_join() {
        let (alice, bob) = ids();
        let mallory = Identity::from_seed(&[99u8; 32]);
        let init = nayr_session_hello(&alice, &bob.public(), &[5u8; 32], &[6u8; 16]);
        // Bob only accepts alice's key; mallory's hello is refused.
        let m_init = nayr_session_hello(&mallory, &bob.public(), &[8u8; 32], &[9u8; 16]);
        assert!(nayr_session_accept(&m_init.hello, &bob, &alice.public(), &[7u8; 32], 0).is_err());
        assert!(nayr_session_accept(&init.hello, &bob, &alice.public(), &[7u8; 32], 0).is_ok());
    }

    #[test]
    fn replayed_frame_is_refused() {
        let (alice, bob) = ids();
        let init = nayr_session_hello(&alice, &bob.public(), &[5u8; 32], &[6u8; 16]);
        let (resp, mut bob_s) =
            nayr_session_accept(&init.hello, &bob, &alice.public(), &[7u8; 32], 0).unwrap();
        let (confirm, mut alice_s) =
            nayr_session_confirm(&init, &resp.reply, &bob.public(), 0).unwrap();
        nayr_session_verify_confirm(&resp, &confirm).unwrap();
        let sealed = alice_s.seal(b"h", b"once").unwrap();
        assert!(bob_s.open(b"h", &sealed).is_ok());
        let again = bob_s.open(b"h", &sealed).unwrap_err();
        assert_eq!(again.code, ErrorCode::SequenceMismatch);
    }

    #[test]
    fn ack_nack_retry_drive_retransmission() {
        let (alice, bob) = ids();
        let init = nayr_session_hello(&alice, &bob.public(), &[5u8; 32], &[6u8; 16]);
        let (resp, _bob) =
            nayr_session_accept(&init.hello, &bob, &alice.public(), &[7u8; 32], 0).unwrap();
        let (confirm, mut s) = nayr_session_confirm(&init, &resp.reply, &bob.public(), 0).unwrap();
        nayr_session_verify_confirm(&resp, &confirm).unwrap();
        s.track(1, 0);
        s.track(2, 0);
        s.track(3, 0);
        assert!(s.on_ack(1));
        assert!(s.on_nack(2, 100));
        assert_eq!(s.on_retry(120), vec![2, 3]);
        assert_eq!(s.due(700), vec![2, 3]);
        assert_eq!(s.outstanding(), vec![2, 3]);
        s.close();
        assert!(s.seal(b"h", b"x").is_err());
    }
}
