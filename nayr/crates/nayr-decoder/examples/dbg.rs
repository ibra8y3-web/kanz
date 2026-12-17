use nayr_geometry::{Layout, SymbolOrder, BITS_PER_CELL};
use nayr_profiles::NVGF_STATIC_1 as P;
use nayr_render::{container_bytes, render_static, RenderOptions};
use nayr_vision::ops::{detect_frame, rectify};

fn main() {
    let mut frame = nayr_wire::FrameHeader::new(nayr_wire::MessageType::Data, [9u8; 16], 1, 0, 1, 0, 40)
        .encode()
        .to_vec();
    frame.extend_from_slice(&(0..40u32).map(|i| (i * 17 % 251) as u8).collect::<Vec<u8>>());
    let crc = nayr_wire::crc32c(&frame);
    frame.extend_from_slice(&crc.to_be_bytes());
    let r = render_static(P, &frame, RenderOptions { target_width_px: 900 }).unwrap();
    println!("render {} px, ppc {}", r.canvas.width, r.px_per_cell);
    let det = detect_frame(&r.canvas).unwrap();
    println!("quad {:?}", det.quad);
    let layout = Layout::new(P);
    let s = 24u32;
    let rect = rectify(&r.canvas, &det.quad, layout.width() as u32 * s, layout.height() as u32 * s);
    let payload = container_bytes(P, &frame).unwrap();
    let order = SymbolOrder::new(P);
    let expect = order.bytes_to_symbols(&payload, BITS_PER_CELL);
    let sf = s as f64;
    let (ox, oy) = layout.payload_origin();
    let mut mism = 0;
    let mut sums = vec![];
    let mut offs = vec![];
    for idx in 0..P.cells() {
        let (row, col) = layout.payload_coords(idx);
        let x = ox + col as f64;
        let y = oy + row as f64;
        let steps = 24u32;
        let margin = 0.05;
        let (mut sum, mut wx, mut wy) = (0.0, 0.0, 0.0);
        for iy in 0..steps {
            for ix in 0..steps {
                let fx = x + margin + (1.0 - 2.0 * margin) * (ix as f64 + 0.5) / steps as f64;
                let fy = y + margin + (1.0 - 2.0 * margin) * (iy as f64 + 0.5) / steps as f64;
                let px = (fx * sf) as u32;
                let py = (fy * sf) as u32;
                let d = (255 - rect.get(px, py)) as f64 / 255.0;
                sum += d;
                wx += d * fx;
                wy += d * fy;
            }
        }
        let (cx, cy) = if sum > 1e-9 { (wx / sum, wy / sum) } else { (x + 0.5, y + 0.5) };
        sums.push(sum);
        let dx = cx - (x + 0.5);
        let dy = cy - (y + 0.5);
        offs.push((dx, dy));
        let es = expect[idx];
        let ep = (es & 0x0F) as usize;
        let (ex, ey) = nayr_geometry::CONSTELLATION[ep];
        if (dx - ex).abs() > 0.08 || (dy - ey).abs() > 0.08 {
            mism += 1;
            if mism < 6 {
                println!("cell {} ({},{}) measured ({:.3},{:.3}) expected ({:.3},{:.3}) sum {:.1} sym {}",
                    idx, row, col, dx, dy, ex, ey, sum, es);
            }
        }
    }
    println!("offset mismatches: {}/{}", mism, P.cells());
    let mut sorted = sums.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("sum min {:.2} p10 {:.2} p50 {:.2} p90 {:.2} max {:.2}",
        sorted[0], sorted[sorted.len()/10], sorted[sorted.len()/2], sorted[sorted.len()*9/10], sorted[sorted.len()-1]);
    let mut small = 0; let mut large = 0;
    for idx in 0..P.cells() { if expect[idx] & 0x10 != 0 { large += 1 } else { small += 1 } }
    println!("expected radius classes: small {} large {}", small, large);
    let mean_off_x: f64 = offs.iter().map(|o| o.0).sum::<f64>() / offs.len() as f64;
    let mean_off_y: f64 = offs.iter().map(|o| o.1).sum::<f64>() / offs.len() as f64;
    println!("mean offset ({:.4},{:.4})", mean_off_x, mean_off_y);
}
