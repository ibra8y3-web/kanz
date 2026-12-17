//! Test-vector tool (spec §18).
//!
//! `protocol-validator --generate <dir>` writes the canonical vectors.
//! `protocol-validator --check <dir>` recomputes them and fails if anything
//! drifted, which is how an independent implementation can be compared.

use nayr_core::Limits;
use nayr_data::{hex, ContentModel};
use nayr_wire::{Frame, FrameHeader, MessageType};

fn vector_frame() -> (Vec<u8>, ContentModel) {
    let model = ContentModel::from_text("NAYR test vector 1");
    let body = model.encode();
    let mut h = FrameHeader::new(MessageType::Data, [0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77,
        0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF], 0x01020304, 0, 1, 0, body.len() as u32);
    h.flags = 0x01;
    let frame = Frame::new(h, body).encode();
    (frame, model)
}

fn build() -> String {
    let (frame, model) = vector_frame();
    let header = &frame[..48];
    let body = &frame[48..frame.len() - 4];
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str("  \"protocol\": \"NAYR/1\",\n");
    out.push_str("  \"vectors\": [\n");
    out.push_str(&format!(
        "    {{\"name\": \"header\", \"bytes\": \"{}\", \"header_crc32c\": {}}},\n",
        hex(header),
        nayr_wire::crc32c(&header[0..44])
    ));
    out.push_str(&format!(
        "    {{\"name\": \"content-model\", \"bytes\": \"{}\", \"sha256\": \"{}\"}},\n",
        hex(body),
        hex(&model.payload_sha256)
    ));
    out.push_str(&format!(
        "    {{\"name\": \"frame\", \"bytes\": \"{}\", \"frame_crc32c\": {}}},\n",
        hex(&frame),
        nayr_wire::crc32c(&frame[..frame.len() - 4])
    ));
    out.push_str(&format!(
        "    {{\"name\": \"crc32c-check\", \"input\": \"{}\", \"crc32c\": {}}}\n",
        hex(b"123456789"),
        nayr_wire::crc32c(b"123456789")
    ));
    out.push_str("  ]\n}\n");
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("--check");
    let dir = args.get(2).cloned().unwrap_or_else(|| "visual-spec/test-vectors".to_string());
    let path = format!("{}/protocol-vectors.json", dir);
    let generated = build();
    match mode {
        "--generate" => {
            std::fs::create_dir_all(&dir).expect("create dir");
            std::fs::write(&path, &generated).expect("write vectors");
            println!("wrote {}", path);
        }
        _ => {
            let existing = std::fs::read_to_string(&path).unwrap_or_default();
            if existing == generated {
                println!("vectors match {}", path);
            } else {
                println!("VECTORS DIFFER from {}", path);
                std::process::exit(1);
            }
        }
    }
    // also verify the frame parses and the body verifies
    let (frame, _model) = vector_frame();
    match Frame::parse(&frame, &Limits::default()) {
        Ok(f) => {
            let ok = ContentModel::decode(&f.body, &Limits::default()).is_ok();
            println!("frame parses, content model verifies: {}", ok);
            if !ok {
                std::process::exit(1);
            }
        }
        Err(e) => {
            println!("vector frame does not parse: {}", e);
            std::process::exit(1);
        }
    }
}
