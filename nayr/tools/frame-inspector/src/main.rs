//! Frame inspector: `frame-inspector <hex-or-file>`.
//!
//! Prints the header field by field, verifies both CRCs, and if the body is a
//! content model, prints the preview the application would show a user.

use nayr_core::Limits;
use nayr_wire::{Frame, FrameHeader};

fn hex_to_bytes(s: &str) -> Vec<u8> {
    let clean: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    clean
        .as_bytes()
        .chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap())
        .collect()
}

fn main() {
    let arg = match std::env::args().nth(1) {
        Some(a) => a,
        None => {
            eprintln!("usage: frame-inspector <hex-string | file>");
            std::process::exit(2);
        }
    };
    let bytes = match std::fs::read(&arg) {
        Ok(b) => b,
        Err(_) => hex_to_bytes(&arg),
    };
    match FrameHeader::decode_raw(&bytes) {
        Ok(h) => {
            println!("magic        NAYR");
            println!("version      {}", h.version);
            println!("header len   {}", nayr_wire::HEADER_LEN);
            println!("message type {} ({})", h.message_type.name(), h.message_type as u8);
            println!("flags        0x{:02X}", h.flags);
            println!("session id   {:02x?}", h.session_id);
            println!("sequence     {}", h.sequence);
            println!("frame index  {}/{}", h.frame_index, h.frame_count);
            println!("fragment     {} bytes", h.fragment_length);
            println!("total length {} bytes", h.total_message_length);
        }
        Err(e) => {
            println!("header error: {}", e);
            std::process::exit(1);
        }
    }
    match Frame::parse(&bytes, &Limits::default()) {
        Ok(f) => {
            println!("validation   OK (header CRC32C and frame CRC32C match)");
            match nayr_data::ContentModel::decode(&f.body, &Limits::default()) {
                Ok(m) => {
                    let p = m.preview();
                    println!("content      {} ({} bytes) sha256 {}", p.content_type.name(), p.length, p.sha256_hex);
                    if let Some(t) = p.text_preview {
                        println!("preview      {}", t);
                    }
                }
                Err(e) => println!("body         not a content model: {}", e),
            }
        }
        Err(e) => {
            println!("validation   FAILED: {}", e);
            std::process::exit(1);
        }
    }
}
