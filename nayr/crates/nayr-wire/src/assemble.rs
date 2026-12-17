//! Reassembly of a multi-frame message (spec §7.3).
//!
//! Rules implemented here:
//!  * frames of one message share session id, sequence and message type;
//!  * frames may arrive in any order;
//!  * duplicates are detected and never delivered twice;
//!  * a message is only produced when every frame is present and the fragment
//!    total equals the declared message length;
//!  * nothing partial is ever returned as a message.

use crate::frame::Frame;
use crate::types::MessageType;
use nayr_core::{err, ErrorCode, Limits, NayrError, NayrResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub message_type: MessageType,
    pub flags: u8,
    pub session_id: [u8; 16],
    pub sequence: u32,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptOutcome {
    Accepted,
    Duplicate,
    Complete(Message),
}

#[derive(Debug, Clone)]
pub struct MessageAssembler {
    limits: Limits,
    message_type: Option<MessageType>,
    flags: u8,
    session_id: [u8; 16],
    sequence: u32,
    frame_count: u16,
    total_len: u32,
    parts: Vec<Option<Vec<u8>>>,
    received: usize,
    duplicates: usize,
}

impl MessageAssembler {
    pub fn new(limits: Limits) -> Self {
        MessageAssembler {
            limits,
            message_type: None,
            flags: 0,
            session_id: [0u8; 16],
            sequence: 0,
            frame_count: 0,
            total_len: 0,
            parts: Vec::new(),
            received: 0,
            duplicates: 0,
        }
    }

    pub fn is_started(&self) -> bool {
        self.message_type.is_some()
    }

    pub fn received_count(&self) -> usize {
        self.received
    }

    pub fn duplicate_count(&self) -> usize {
        self.duplicates
    }

    pub fn frame_count(&self) -> u16 {
        self.frame_count
    }

    pub fn total_message_length(&self) -> u32 {
        self.total_len
    }

    /// Indices still missing, ascending. Empty means the message is complete.
    pub fn missing(&self) -> Vec<u16> {
        self.parts
            .iter()
            .enumerate()
            .filter(|(_, p)| p.is_none())
            .map(|(i, _)| i as u16)
            .collect()
    }

    pub fn accept(&mut self, frame: Frame) -> NayrResult<AcceptOutcome> {
        let h = &frame.header;
        if self.message_type.is_none() {
            if h.frame_count > self.limits.max_frames {
                return err(ErrorCode::InvalidFrameCount, "frame count exceeds limit");
            }
            if h.total_message_length as usize > self.limits.max_message_bytes {
                return err(ErrorCode::MessageTooLarge, "message exceeds size limit");
            }
            self.message_type = Some(h.message_type);
            self.flags = h.flags;
            self.session_id = h.session_id;
            self.sequence = h.sequence;
            self.frame_count = h.frame_count;
            self.total_len = h.total_message_length;
            self.parts = vec![None; h.frame_count as usize];
        } else {
            if h.session_id != self.session_id {
                return err(ErrorCode::SessionMismatch, "frame belongs to a different session");
            }
            if h.sequence != self.sequence {
                return err(
                    ErrorCode::SequenceMismatch,
                    format!("frame sequence {} != message sequence {}", h.sequence, self.sequence),
                );
            }
            if Some(h.message_type) != self.message_type {
                return err(ErrorCode::MessageTypeMismatch, "frame message type differs from the message");
            }
            if h.frame_count != self.frame_count {
                return err(
                    ErrorCode::InvalidFrameCount,
                    format!("frame count {} != message frame count {}", h.frame_count, self.frame_count),
                );
            }
            if h.total_message_length != self.total_len {
                return err(
                    ErrorCode::InvalidTotalLength,
                    format!(
                        "total length {} != message total length {}",
                        h.total_message_length, self.total_len
                    ),
                );
            }
        }

        let idx = h.frame_index as usize;
        if self.parts[idx].is_some() {
            self.duplicates += 1;
            return Ok(AcceptOutcome::Duplicate);
        }
        self.parts[idx] = Some(frame.body);
        self.received += 1;

        if self.received == self.frame_count as usize {
            let msg = self.assemble()?;
            return Ok(AcceptOutcome::Complete(msg));
        }
        Ok(AcceptOutcome::Accepted)
    }

    pub fn assemble(&self) -> NayrResult<Message> {
        let mt = self
            .message_type
            .ok_or_else(|| NayrError::new(ErrorCode::MissingFrames, "no frame received yet"))?;
        if self.received != self.frame_count as usize {
            return err(
                ErrorCode::MissingFrames,
                format!("{} of {} frames received", self.received, self.frame_count),
            );
        }
        let mut body = Vec::with_capacity(self.total_len as usize);
        for p in &self.parts {
            match p {
                Some(chunk) => body.extend_from_slice(chunk),
                None => return err(ErrorCode::MissingFrames, "incomplete frame set"),
            }
        }
        if body.len() != self.total_len as usize {
            return err(
                ErrorCode::InvalidTotalLength,
                format!("reassembled {} bytes, header declared {}", body.len(), self.total_len),
            );
        }
        Ok(Message {
            message_type: mt,
            flags: self.flags,
            session_id: self.session_id,
            sequence: self.sequence,
            body,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::header::FrameHeader;

    fn frame(idx: u16, count: u16, seq: u32, sid: [u8; 16], body: &[u8], total: u32) -> Frame {
        let h = FrameHeader::new(MessageType::Data, sid, seq, idx, count, body.len() as u32, total);
        Frame::new(h, body.to_vec())
    }

    #[test]
    fn out_of_order_and_duplicates() {
        let sid = [1u8; 16];
        let chunks: [&[u8]; 3] = [b"AAA", b"BBBB", b"CC"];
        let total = 9u32;
        let mut a = MessageAssembler::new(Limits::default());
        assert_eq!(a.accept(frame(2, 3, 5, sid, chunks[2], total)).unwrap(), AcceptOutcome::Accepted);
        assert_eq!(a.missing(), vec![0, 1]);
        assert_eq!(a.accept(frame(0, 3, 5, sid, chunks[0], total)).unwrap(), AcceptOutcome::Accepted);
        assert_eq!(a.accept(frame(0, 3, 5, sid, chunks[0], total)).unwrap(), AcceptOutcome::Duplicate);
        assert_eq!(a.duplicate_count(), 1);
        match a.accept(frame(1, 3, 5, sid, chunks[1], total)).unwrap() {
            AcceptOutcome::Complete(m) => {
                assert_eq!(m.body, b"AAABBBBCC".to_vec());
                assert_eq!(m.sequence, 5);
            }
            other => panic!("expected complete, got {:?}", other),
        }
    }

    #[test]
    fn incomplete_message_is_never_delivered() {
        let sid = [2u8; 16];
        let mut a = MessageAssembler::new(Limits::default());
        a.accept(frame(0, 2, 1, sid, b"xx", 4)).unwrap();
        assert_eq!(a.assemble().unwrap_err().code, ErrorCode::MissingFrames);
    }

    #[test]
    fn session_and_sequence_confusion_rejected() {
        let mut a = MessageAssembler::new(Limits::default());
        a.accept(frame(0, 2, 1, [1u8; 16], b"aa", 4)).unwrap();
        assert_eq!(
            a.accept(frame(1, 2, 1, [2u8; 16], b"bb", 4)).unwrap_err().code,
            ErrorCode::SessionMismatch
        );
        assert_eq!(
            a.accept(frame(1, 2, 2, [1u8; 16], b"bb", 4)).unwrap_err().code,
            ErrorCode::SequenceMismatch
        );
        assert_eq!(
            a.accept(frame(1, 3, 1, [1u8; 16], b"bb", 6)).unwrap_err().code,
            ErrorCode::InvalidFrameCount
        );
        assert_eq!(
            a.accept(frame(1, 2, 1, [1u8; 16], b"bb", 99)).unwrap_err().code,
            ErrorCode::InvalidTotalLength
        );
    }

    #[test]
    fn total_length_disagreement_caught_at_assembly() {
        let sid = [3u8; 16];
        let mut a = MessageAssembler::new(Limits::default());
        a.accept(frame(0, 2, 1, sid, b"aaa", 10)).unwrap();
        assert_eq!(
            a.accept(frame(1, 2, 1, sid, b"bbb", 10)).unwrap_err().code,
            ErrorCode::InvalidTotalLength
        );
    }
}
