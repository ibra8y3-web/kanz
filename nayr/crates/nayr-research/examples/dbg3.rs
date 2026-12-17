use nayr_research::design_a::DesignA;
use nayr_vision::degrade;
use nayr_vision::ops::{convex_hull, detect_frame, label_dark_components, otsu_threshold};

fn main() {
    let d = DesignA::new(38, 32, 32);
    let payload: Vec<u8> = (0..40u32).map(|i| (i * 7 % 256) as u8).collect();
    let img = d.render(&nayr_research::wire::wrap(&payload), 512);
    for deg in [0.0f64, 30.0, 45.0, 90.0] {
        let c = degrade::rotate(&img, deg, 255);
        match detect_frame(&c) {
            Ok(det) => println!("deg {:5} quad {:?}", deg, det.quad),
            Err(e) => {
                println!("deg {:5} FAILED {}", deg, e);
                let t = otsu_threshold(&c);
                let dark: Vec<bool> = c.px.iter().map(|&p| p <= t).collect();
                let (labels, comps) = label_dark_components(&dark, c.width, c.height);
                let biggest = comps.iter().max_by_key(|k| k.area).unwrap();
                println!("   thresh {} biggest area {} bbox ({},{})-({},{})", t, biggest.area, biggest.min_x, biggest.min_y, biggest.max_x, biggest.max_y);
                let mut boundary = vec![];
                for y in biggest.min_y..=biggest.max_y {
                    for x in biggest.min_x..=biggest.max_x {
                        let idx = (y as usize) * c.width as usize + x as usize;
                        if labels[idx] != biggest.label { continue; }
                        let mut edge = false;
                        for (dx, dy) in [(-1i64,0i64),(1,0),(0,-1),(0,1)] {
                            let nx = x as i64 + dx; let ny = y as i64 + dy;
                            if nx < 0 || ny < 0 || nx >= c.width as i64 || ny >= c.height as i64 { edge = true; break; }
                            if labels[(ny as usize) * c.width as usize + nx as usize] != biggest.label { edge = true; break; }
                        }
                        if edge { boundary.push((x as f64 + 0.5, y as f64 + 0.5)); }
                    }
                }
                let hull = convex_hull(boundary.clone());
                println!("   boundary {} hull {}", boundary.len(), hull.len());
            }
        }
    }
}
