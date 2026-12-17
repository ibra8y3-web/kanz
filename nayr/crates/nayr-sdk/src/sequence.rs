//! Phase D on top of the single-frame API: one message becomes an ordered
//! sequence of frames, and an unordered, lossy stream of photos becomes that
//! message again.
//!
//! The single-frame path is unchanged; everything here composes it, so a frame
//! produced by [`nayr_encode_sequence`] is an ordinary NAYR/1 frame that any
//! conforming decoder can read.

use crate::{Decoder, EncodedMessage, Encoder};
use nayr_core::{err, ErrorCode, Limits, NayrResult};
use nayr_data::ContentModel;
use nayr_decoder::decode_static;
use nayr_render::Canvas;
use nayr_temporal::{split_message, FrameOutcome, Progress, ReceiverSnapshot, SequenceReceiver};
use nayr_wire::{flags, Frame, FrameHeader, MessageType};

/// Bytes a frame spends on header and frame CRC, measured by encoding an empty
/// frame rather than assumed, so it stays correct if the wire format changes.
pub fn frame_overhead() -> usize {
    Frame::new(FrameHeader::new(MessageType::Data, [0u8; 16], 1, 0, 1, 0, 0), Vec::new())
        .encode()
        .len()
}

/// Largest body fragment one frame of this profile can carry.
pub fn fragment_size_for(enc: &Encoder) -> usize {
    enc.profile.frame_capacity().saturating_sub(frame_overhead())
}

/// Split content into as many frames as it needs, sized to fill this profile.
/// `fragment_size` overrides the automatic size (used by tests and by the app's
/// "small frames for hard lighting" option).
pub fn nayr_encode_sequence(
    enc: &Encoder,
    content: &ContentModel,
    session_id: [u8; 16],
    sequence: u32,
    fragment_size: Option<usize>,
) -> NayrResult<Vec<EncodedMessage>> {
    let body = content.encode();
    let overhead = frame_overhead();
    let fs = fragment_size.unwrap_or_else(|| fragment_size_for(enc));
    if fs == 0 {
        return err(ErrorCode::InvalidArgument, "profile is too small to carry any payload");
    }
    if fs + overhead > enc.profile.frame_capacity() {
        return err(
            ErrorCode::LimitExceeded,
            format!(
                "a {}-byte fragment needs {} bytes but the profile holds {}",
                fs,
                fs + overhead,
                enc.profile.frame_capacity()
            ),
        );
    }
    let frames = split_message(MessageType::Data, session_id, sequence, 0, &body, fs, &enc.limits)?;
    let last = frames.len() - 1;
    let mut out = Vec::with_capacity(frames.len());
    for (i, mut f) in frames.into_iter().enumerate() {
        if i == last {
            f.header.flags |= flags::FINAL;
        }
        let frame_bytes = f.encode();
        if frame_bytes.len() > enc.profile.frame_capacity() {
            return err(ErrorCode::LimitExceeded, "sequence frame exceeded the profile capacity");
        }
        out.push(EncodedMessage {
            frame_bytes,
            content: content.clone(),
            profile: enc.profile,
            session_id,
            sequence,
            capacity_bytes: enc.profile.frame_capacity(),
        });
    }
    Ok(out)
}

/// A fully reassembled multi-frame message.
#[derive(Debug, Clone)]
pub struct SequenceResult {
    pub message_type: MessageType,
    pub session_id: [u8; 16],
    pub sequence: u32,
    pub content: ContentModel,
    pub frames: usize,
    pub duplicates: usize,
    pub foreign: usize,
    /// Images that could not be decoded at all (blur, glare, wrong code). They
    /// are reported, never silently dropped: their frames show up as missing.
    pub undecodable_images: usize,
}

/// Receiving side of a multi-frame transfer, with resume support.
pub struct SequenceReader {
    receiver: SequenceReceiver,
    duplicates: usize,
    foreign: usize,
    undecodable: usize,
}

impl SequenceReader {
    pub fn new(limits: Limits) -> Self {
        SequenceReader {
            receiver: SequenceReceiver::new(limits),
            duplicates: 0,
            foreign: 0,
            undecodable: 0,
        }
    }

    /// Feed one already-decoded frame (wire bytes).
    pub fn accept_frame_bytes(&mut self, bytes: &[u8], limits: &Limits) -> NayrResult<FrameOutcome> {
        let frame = Frame::parse(bytes, limits)?;
        let outcome = self.receiver.accept(frame)?;
        if outcome == FrameOutcome::Duplicate {
            self.duplicates += 1;
        }
        if outcome == FrameOutcome::Foreign {
            self.foreign += 1;
        }
        Ok(outcome)
    }

    /// Photograph -> frame -> receiver. A photo that yields no frame is counted
    /// and skipped so one bad picture does not abort the whole transfer.
    pub fn accept_image(&mut self, dec: &Decoder, image: &Canvas) -> Option<FrameOutcome> {
        match decode_static(image, dec.profile) {
            Ok(d) => match self.accept_frame_bytes(&d.frame_bytes, &dec.limits) {
                Ok(o) => Some(o),
                Err(_) => {
                    self.undecodable += 1;
                    None
                }
            },
            Err(_) => {
                self.undecodable += 1;
                None
            }
        }
    }

    pub fn progress(&self) -> Progress {
        self.receiver.progress()
    }

    /// Frames the sender must resend, in index order. This is what a RETRY or
    /// NACK message carries.
    pub fn missing(&self) -> Vec<u16> {
        self.receiver.progress().missing
    }

    pub fn is_complete(&self) -> bool {
        self.receiver.is_complete()
    }

    pub fn undecodable_images(&self) -> usize {
        self.undecodable
    }

    /// Hand over the reassembled payload with its content type and label.
    pub fn finish_payload(&self) -> NayrResult<crate::Payload> {
        let msg = self.receiver.message()?;
        let model = ContentModel::decode(&msg.body, &Limits::default())?;
        Ok(crate::Payload {
            content_type: model.content_type,
            label: model.label.and_then(|l| String::from_utf8(l).ok()),
            data: model.payload,
        })
    }

    /// Hand over the message. Fails with `MISSING_FRAMES` while anything is
    /// missing: an incomplete transfer is never returned as content.
    pub fn finish(&self) -> NayrResult<SequenceResult> {
        let msg = self.receiver.message()?;
        let content = ContentModel::decode(&msg.body, &Limits::default())?;
        Ok(SequenceResult {
            message_type: msg.message_type,
            session_id: msg.session_id,
            sequence: msg.sequence,
            content,
            frames: self.receiver.progress().total,
            duplicates: self.duplicates,
            foreign: self.foreign,
            undecodable_images: self.undecodable,
        })
    }

    /// Save the reception state so a transfer can continue after the app is
    /// closed, the phone is locked, or the camera is restarted.
    pub fn snapshot(&self) -> ReceiverSnapshot {
        self.receiver.snapshot()
    }

    /// Continue from a saved state. Previously received frames are not needed
    /// again; only the missing ones are asked for.
    pub fn restore(snapshot: &ReceiverSnapshot, limits: Limits) -> Self {
        SequenceReader {
            receiver: SequenceReceiver::restore(snapshot, limits),
            duplicates: 0,
            foreign: 0,
            undecodable: 0,
        }
    }
}

/// Whole-sequence convenience call: decode every image and reassemble.
pub fn nayr_decode_sequence(dec: &Decoder, images: &[Canvas]) -> NayrResult<SequenceResult> {
    let mut reader = SequenceReader::new(dec.limits);
    for img in images {
        reader.accept_image(dec, img);
    }
    reader.finish()
}

/// Recovery request for an incomplete transfer: the frame indices to resend.
pub fn nayr_recover(reader: &SequenceReader) -> Vec<u16> {
    reader.missing()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{nayr_create_decoder, nayr_create_encoder, nayr_render};
    use nayr_data::ContentType;
    use nayr_profiles::NVGF_STATIC_1;

    fn payload(n: usize) -> ContentModel {
        let text: String = (0..n).map(|i| (b'a' + (i % 26) as u8) as char).collect();
        ContentModel::new(ContentType::Text, text.into_bytes())
    }

    #[test]
    fn sequence_roundtrip_through_images() {
        let enc = nayr_create_encoder(NVGF_STATIC_1).unwrap();
        let dec = nayr_create_decoder(NVGF_STATIC_1).unwrap();
        let content = payload(1200);
        let frames = nayr_encode_sequence(&enc, &content, [3u8; 16], 1, None).unwrap();
        assert!(frames.len() > 1, "1200 bytes must need more than one frame");
        let mut images = Vec::new();
        for f in &frames {
            images.push(nayr_render(&enc, f, 640).unwrap());
        }
        let res = nayr_decode_sequence(&dec, &images).unwrap();
        assert_eq!(res.frames, frames.len());
        assert_eq!(res.content.payload, content.payload);
    }

    #[test]
    fn missing_frame_is_reported_not_returned() {
        let enc = nayr_create_encoder(NVGF_STATIC_1).unwrap();
        let dec = nayr_create_decoder(NVGF_STATIC_1).unwrap();
        let content = payload(900);
        let frames = nayr_encode_sequence(&enc, &content, [4u8; 16], 2, None).unwrap();
        let images: Vec<Canvas> =
            frames.iter().map(|f| nayr_render(&enc, f, 640).unwrap()).collect();
        let mut reader = SequenceReader::new(dec.limits);
        // Skip the second frame.
        for (i, img) in images.iter().enumerate() {
            if i != 1 {
                reader.accept_image(&dec, img);
            }
        }
        assert_eq!(reader.missing(), vec![1]);
        assert!(reader.finish().is_err());
        // The retransmitted frame completes it.
        reader.accept_image(&dec, &images[1]);
        assert!(reader.finish().is_ok());
    }

    #[test]
    fn out_of_order_and_duplicates_are_handled() {
        let enc = nayr_create_encoder(NVGF_STATIC_1).unwrap();
        let dec = nayr_create_decoder(NVGF_STATIC_1).unwrap();
        let content = payload(1500);
        let frames = nayr_encode_sequence(&enc, &content, [5u8; 16], 7, None).unwrap();
        let images: Vec<Canvas> =
            frames.iter().map(|f| nayr_render(&enc, f, 512).unwrap()).collect();
        let mut reader = SequenceReader::new(dec.limits);
        let mut order: Vec<usize> = (0..images.len()).rev().collect();
        order.push(0);
        order.push(images.len() - 1);
        for i in order {
            reader.accept_image(&dec, &images[i]);
        }
        assert_eq!(reader.progress().duplicates, 2);
        let res = reader.finish().unwrap();
        assert_eq!(res.content.payload, content.payload);
    }

    #[test]
    fn interrupted_transfer_resumes_from_snapshot() {
        let enc = nayr_create_encoder(NVGF_STATIC_1).unwrap();
        let dec = nayr_create_decoder(NVGF_STATIC_1).unwrap();
        let content = payload(1400);
        let frames = nayr_encode_sequence(&enc, &content, [6u8; 16], 9, None).unwrap();
        let images: Vec<Canvas> =
            frames.iter().map(|f| nayr_render(&enc, f, 640).unwrap()).collect();
        let mut reader = SequenceReader::new(dec.limits);
        reader.accept_image(&dec, &images[0]);
        reader.accept_image(&dec, &images[2]);
        let snap = reader.snapshot();
        drop(reader);
        let mut resumed = SequenceReader::restore(&snap, dec.limits);
        assert_eq!(resumed.progress().received, 2);
        assert_eq!(resumed.missing(), vec![1, 3]);
        resumed.accept_image(&dec, &images[1]);
        resumed.accept_image(&dec, &images[3]);
        assert_eq!(resumed.finish().unwrap().content.payload, content.payload);
    }

    #[test]
    fn an_undecodable_photo_does_not_abort_the_transfer() {
        let enc = nayr_create_encoder(NVGF_STATIC_1).unwrap();
        let dec = nayr_create_decoder(NVGF_STATIC_1).unwrap();
        let content = payload(600);
        let frames = nayr_encode_sequence(&enc, &content, [7u8; 16], 1, None).unwrap();
        let blank = Canvas { width: 320, height: 320, px: vec![255u8; 320 * 320] };
        let mut reader = SequenceReader::new(dec.limits);
        assert!(reader.accept_image(&dec, &blank).is_none());
        assert_eq!(reader.undecodable_images(), 1);
        for f in &frames {
            reader.accept_image(&dec, &nayr_render(&enc, f, 640).unwrap());
        }
        assert!(reader.finish().is_ok());
    }
}
