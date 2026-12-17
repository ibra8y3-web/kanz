//! # NAYR Temporal Engine
//!
//! Turns one logical message into an ordered sequence of NAYR/1 frames, and
//! turns an unordered, lossy stream of received frames back into that message.
//!
//! What it guarantees (spec §6.9, §7.3, §16.4):
//!   * every frame carries its index, the count, the session and the sequence;
//!   * frames may arrive in any order, be duplicated, or be lost;
//!   * a duplicate is reported and never counted twice;
//!   * a missing frame is reported with its index so the sender can retransmit;
//!   * a transfer can be interrupted and resumed: the receiver keeps a snapshot
//!     and continues from exactly where it stopped;
//!   * nothing incomplete is ever handed over as a message.

use nayr_core::{err, ErrorCode, Limits, NayrResult};
use nayr_wire::{Frame, FrameHeader, Message, MessageAssembler, MessageType};

/// Split a body into frames of at most `fragment_size` bytes.
pub fn split_message(
    message_type: MessageType,
    session_id: [u8; 16],
    sequence: u32,
    flags: u8,
    body: &[u8],
    fragment_size: usize,
    limits: &Limits,
) -> NayrResult<Vec<Frame>> {
    if body.is_empty() {
        return err(ErrorCode::InvalidArgument, "cannot split an empty body");
    }
    if body.len() > limits.max_message_bytes {
        return err(ErrorCode::MessageTooLarge, "body exceeds the message limit");
    }
    if fragment_size == 0 || fragment_size > limits.max_fragment_bytes {
        return err(ErrorCode::InvalidArgument, "fragment size outside the configured limits");
    }
    let count = (body.len() + fragment_size - 1) / fragment_size;
    if count > limits.max_frames as usize {
        return err(
            ErrorCode::InvalidFrameCount,
            format!("{} frames exceed the limit of {}", count, limits.max_frames),
        );
    }
    let mut frames = Vec::with_capacity(count);
    for i in 0..count {
        let start = i * fragment_size;
        let end = (start + fragment_size).min(body.len());
        let mut h = FrameHeader::new(
            message_type,
            session_id,
            sequence,
            i as u16,
            count as u16,
            0,
            body.len() as u32,
        );
        h.flags = flags;
        frames.push(Frame::new(h, body[start..end].to_vec()));
    }
    Ok(frames)
}

/// Why a received frame was not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    /// Stored, message still incomplete.
    Stored,
    /// Already had this frame; ignored.
    Duplicate,
    /// This frame completed the message.
    Complete,
    /// Belongs to another session or sequence; ignored by this receiver.
    Foreign,
}

#[derive(Debug, Clone)]
pub struct Progress {
    pub received: usize,
    pub total: usize,
    pub missing: Vec<u16>,
    pub duplicates: usize,
}

/// Receive side of a multi-frame transfer.
#[derive(Debug, Clone)]
pub struct SequenceReceiver {
    assembler: MessageAssembler,
    foreign: usize,
    session: Option<[u8; 16]>,
    sequence: Option<u32>,
    message_type: Option<MessageType>,
    flags: u8,
}

impl SequenceReceiver {
    pub fn new(limits: Limits) -> Self {
        SequenceReceiver {
            assembler: MessageAssembler::new(limits),
            foreign: 0,
            session: None,
            sequence: None,
            message_type: None,
            flags: 0,
        }
    }

    pub fn accept(&mut self, frame: Frame) -> NayrResult<FrameOutcome> {
        if let (Some(s), Some(q)) = (self.session, self.sequence) {
            if frame.header.session_id != s || frame.header.sequence != q {
                self.foreign += 1;
                return Ok(FrameOutcome::Foreign);
            }
        }
        let was_started = self.assembler.is_started();
        let count_before = self.assembler.received_count();
        let outcome = self.assembler.accept(frame.clone())?;
        if !was_started {
            self.session = Some(frame.header.session_id);
            self.sequence = Some(frame.header.sequence);
            self.message_type = Some(frame.header.message_type);
            self.flags = frame.header.flags;
        }
        let _ = count_before;
        Ok(match outcome {
            nayr_wire::AcceptOutcome::Accepted => FrameOutcome::Stored,
            nayr_wire::AcceptOutcome::Duplicate => FrameOutcome::Duplicate,
            nayr_wire::AcceptOutcome::Complete(_) => FrameOutcome::Complete,
        })
    }

    pub fn progress(&self) -> Progress {
        Progress {
            received: self.assembler.received_count(),
            total: self.assembler.frame_count() as usize,
            missing: self.assembler.missing(),
            duplicates: self.assembler.duplicate_count(),
        }
    }

    pub fn foreign_frames(&self) -> usize {
        self.foreign
    }

    /// The message, only when every frame is present.
    pub fn message(&self) -> NayrResult<Message> {
        self.assembler.assemble()
    }

    pub fn is_complete(&self) -> bool {
        self.assembler.is_started() && self.assembler.missing().is_empty()
    }

    /// Snapshot of what has arrived, for interruption and resume. Storing this
    /// and restoring it later resumes the same transfer without re-receiving
    /// frames that already arrived.
    pub fn snapshot(&self) -> ReceiverSnapshot {
        ReceiverSnapshot {
            assembler: self.assembler.clone(),
            session: self.session,
            sequence: self.sequence,
            message_type: self.message_type,
            flags: self.flags,
            progress: self.progress(),
        }
    }

    pub fn restore(snapshot: &ReceiverSnapshot, _limits: Limits) -> Self {
        let mut r = SequenceReceiver::new(Limits::default());
        r.assembler = snapshot.assembler.clone();
        r.session = snapshot.session;
        r.sequence = snapshot.sequence;
        r.message_type = snapshot.message_type;
        r.flags = snapshot.flags;
        r
    }
}

#[derive(Debug, Clone)]
pub struct ReceiverSnapshot {
    /// The partial message itself, so a resumed receiver does not need to see
    /// the frames it already had again.
    pub assembler: MessageAssembler,
    pub session: Option<[u8; 16]>,
    pub sequence: Option<u32>,
    pub message_type: Option<MessageType>,
    pub flags: u8,
    pub progress: Progress,
}

#[cfg(test)]
mod tests {
    use super::*;
    use nayr_data::ContentModel;

    fn limits() -> Limits {
        Limits::default()
    }

    fn body(n: usize) -> Vec<u8> {
        ContentModel::new(nayr_data::ContentType::Binary, (0..n).map(|i| (i * 7 % 251) as u8).collect())
            .encode()
    }

    #[test]
    fn split_produces_consistent_frames() {
        let b = body(1000);
        let frames = split_message(MessageType::Data, [9u8; 16], 3, 0, &b, 100, &limits()).unwrap();
        assert_eq!(frames.len(), 11);
        for (i, f) in frames.iter().enumerate() {
            assert_eq!(f.header.frame_index as usize, i);
            assert_eq!(f.header.frame_count as usize, frames.len());
            assert_eq!(f.header.total_message_length as usize, b.len());
            assert_eq!(f.header.sequence, 3);
        }
        let total: usize = frames.iter().map(|f| f.body.len()).sum();
        assert_eq!(total, b.len());
    }

    #[test]
    fn out_of_order_duplicates_and_missing() {
        let b = body(500);
        let frames = split_message(MessageType::Data, [1u8; 16], 1, 0, &b, 64, &limits()).unwrap();
        let mut r = SequenceReceiver::new(limits());
        // receive in reverse, with a duplicate in the middle
        for f in frames.iter().rev() {
            r.accept(f.clone()).unwrap();
        }
        assert_eq!(r.accept(frames[3].clone()).unwrap(), FrameOutcome::Duplicate);
        let p = r.progress();
        assert_eq!(p.received, frames.len());
        assert_eq!(p.missing, Vec::<u16>::new());
        assert_eq!(p.duplicates, 1);
        assert!(r.is_complete());
        assert_eq!(r.message().unwrap().body, b);

        // now a lossy transfer
        let mut r2 = SequenceReceiver::new(limits());
        for (i, f) in frames.iter().enumerate() {
            if i % 3 == 1 {
                continue; // drop every third frame
            }
            r2.accept(f.clone()).unwrap();
        }
        let p = r2.progress();
        assert!(!p.missing.is_empty());
        assert_eq!(p.missing.len(), (frames.len() + 2) / 3);
        assert_eq!(r2.message().unwrap_err().code, ErrorCode::MissingFrames);
    }

    #[test]
    fn resume_after_interruption() {
        let b = body(400);
        let frames = split_message(MessageType::Data, [2u8; 16], 7, 0, &b, 50, &limits()).unwrap();
        let mut first = SequenceReceiver::new(limits());
        for f in frames.iter().take(frames.len() / 2) {
            first.accept(f.clone()).unwrap();
        }
        let snap = first.snapshot();
        let received_before = snap.progress.received;
        // simulate a process restart
        let mut second = SequenceReceiver::restore(&snap, limits());
        for f in frames.iter().skip(frames.len() / 2) {
            second.accept(f.clone()).unwrap();
        }
        assert_eq!(second.progress().received, received_before + (frames.len() - frames.len() / 2));
        assert_eq!(second.message().unwrap().body, b);
    }

    #[test]
    fn frames_from_another_session_are_ignored() {
        let b = body(200);
        let a = split_message(MessageType::Data, [1u8; 16], 1, 0, &b, 64, &limits()).unwrap();
        let other = split_message(MessageType::Data, [2u8; 16], 1, 0, &b, 64, &limits()).unwrap();
        let mut r = SequenceReceiver::new(limits());
        r.accept(a[0].clone()).unwrap();
        assert_eq!(r.accept(other[1].clone()).unwrap(), FrameOutcome::Foreign);
        assert_eq!(r.foreign_frames(), 1);
        assert_eq!(r.progress().received, 1);
    }

    #[test]
    fn limits_are_enforced() {
        let b = body(5000);
        let l = Limits { max_frames: 3, ..Limits::default() };
        assert_eq!(
            split_message(MessageType::Data, [0u8; 16], 1, 0, &b, 64, &l).unwrap_err().code,
            ErrorCode::InvalidFrameCount
        );
        assert!(split_message(MessageType::Data, [0u8; 16], 1, 0, &[], 64, &limits()).is_err());
        assert!(split_message(MessageType::Data, [0u8; 16], 1, 0, &b, 0, &limits()).is_err());
    }
}
