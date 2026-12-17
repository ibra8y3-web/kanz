use nayr_geometry::Layout;
use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_render::{render_static, RenderOptions};
use nayr_vision::ops::{detect_frame, rectify};
use std::fs;

fn main() {
    let mut frame = nayr_wire::FrameHeader::new(nayr_wire::MessageType::Data, [9u8; 16], 1, 0, 1, 0, 40)
        .encode()
        .to_vec();
    frame.extend_from_slice(&(0..40u32).map(|i| (i * 17 % 251) as u8).collect::<Vec<u8>>());
    let crc = nayr_wire::crc32c(&frame);
    frame.extend_from_slice(&crc.to_be_bytes());
    let r = render_static(P, &frame, RenderOptions { target_width_px: 900 }).unwrap();
    fs::write("/downloads/dbg-render.png", nayr_render::encode_gray(r.canvas.width, r.canvas.height, &r.canvas.px)).unwrap();
    let det = detect_frame(&r.canvas).unwrap();
    let layout = Layout::new(P);
    let s = 24u32;
    let rect = rectify(&r.canvas, &det.quad, layout.width() as u32 * s, layout.height() as u32 * s);
    fs::write("/downloads/dbg-rect.png", nayr_render::encode_gray(rect.width, rect.height, &rect.px)).unwrap();
    println!("wrote {} {}", rect.width, rect.height);
    // print ascii map of the first payload cells region
    let sf = s as f64;
    let (ox, oy) = layout.payload_origin();
    for row in 0..4 {
        for half in 0..2 {
            let mut line = String::new();
            for col in 0..12 {
                let y = oy + row as f64 + 0.25 + half as f64 * 0.5;
                for q in 0..2 {
                    let x = ox + col as f64 + 0.25 + q as f64 * 0.5;
                    let v = rect.get((x * sf) as u32, (y * sf) as u32);
                    line.push(if v < 128 { '#' } else { '.' });
                }
            }
            println!("{}", line);
        }
    }
}
