//! PNG reader: 8-bit grayscale, RGB, palette-free RGBA and gray+alpha, no
//! interlacing. Returns a grayscale canvas because the NVGF static profile is
//! monochrome; colour inputs are converted with the Rec. 601 luma weights.

use crate::inflate::inflate_zlib;
use nayr_core::{err, ErrorCode, NayrResult};
use nayr_render::Canvas;

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i32 + b as i32 - c as i32;
    let pa = (p - a as i32).abs();
    let pb = (p - b as i32).abs();
    let pc = (p - c as i32).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Decode a PNG byte stream into a grayscale canvas.
pub fn read_png(bytes: &[u8], max_dim: u32) -> NayrResult<Canvas> {
    const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.len() < 8 || bytes[0..8] != SIG {
        return err(ErrorCode::UnsupportedImageFormat, "not a PNG file");
    }
    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut interlace = 0u8;
    let mut idat: Vec<u8> = Vec::new();
    let mut seen_ihdr = false;
    let mut seen_iend = false;

    while pos + 8 <= bytes.len() {
        let len = be32(&bytes[pos..pos + 4]) as usize;
        if pos + 12 + len > bytes.len() {
            return err(ErrorCode::UnsupportedImageFormat, "truncated PNG chunk");
        }
        let kind = &bytes[pos + 4..pos + 8];
        let data = &bytes[pos + 8..pos + 8 + len];
        match kind {
            b"IHDR" => {
                if len != 13 {
                    return err(ErrorCode::UnsupportedImageFormat, "bad IHDR length");
                }
                width = be32(&data[0..4]);
                height = be32(&data[4..8]);
                bit_depth = data[8];
                color_type = data[9];
                interlace = data[12];
                seen_ihdr = true;
            }
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => {
                seen_iend = true;
                break;
            }
            _ => {}
        }
        pos += 12 + len;
    }
    if !seen_ihdr || !seen_iend {
        return err(ErrorCode::UnsupportedImageFormat, "PNG missing IHDR or IEND");
    }
    if bit_depth != 8 {
        return err(
            ErrorCode::UnsupportedImageFormat,
            format!("PNG bit depth {} is not supported (8 only)", bit_depth),
        );
    }
    if interlace != 0 {
        return err(ErrorCode::UnsupportedImageFormat, "interlaced PNG is not supported");
    }
    let channels: usize = match color_type {
        0 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => {
            return err(
                ErrorCode::UnsupportedImageFormat,
                format!("PNG colour type {} is not supported", color_type),
            )
        }
    };
    if width == 0 || height == 0 {
        return err(ErrorCode::UnsupportedImageFormat, "PNG has zero dimension");
    }
    if width > max_dim || height > max_dim {
        return err(
            ErrorCode::ImageTooLarge,
            format!("PNG {}x{} exceeds the {} px limit", width, height, max_dim),
        );
    }
    let raw = inflate_zlib(&idat, (width as usize * height as usize) * (channels + 1) + 1024)
        .map_err(|e| nayr_core::NayrError::new(ErrorCode::UnsupportedImageFormat, format!("PNG data: {}", e)))?;

    let stride = width as usize * channels;
    if raw.len() < (stride + 1) * height as usize {
        return err(ErrorCode::UnsupportedImageFormat, "PNG pixel data is short");
    }
    let mut out = Canvas::new(width, height, 255);
    let mut prev = vec![0u8; stride];
    let mut cur = vec![0u8; stride];
    for y in 0..height as usize {
        let base = y * (stride + 1);
        let filter = raw[base];
        cur.copy_from_slice(&raw[base + 1..base + 1 + stride]);
        match filter {
            0 => {}
            1 => {
                for i in channels..stride {
                    cur[i] = cur[i].wrapping_add(cur[i - channels]);
                }
            }
            2 => {
                for i in 0..stride {
                    cur[i] = cur[i].wrapping_add(prev[i]);
                }
            }
            3 => {
                for i in 0..stride {
                    let left = if i >= channels { cur[i - channels] as u32 } else { 0 };
                    let up = prev[i] as u32;
                    cur[i] = cur[i].wrapping_add(((left + up) / 2) as u8);
                }
            }
            4 => {
                for i in 0..stride {
                    let left = if i >= channels { cur[i - channels] } else { 0 };
                    let up = prev[i];
                    let upleft = if i >= channels { prev[i - channels] } else { 0 };
                    cur[i] = cur[i].wrapping_add(paeth(left, up, upleft));
                }
            }
            other => {
                return err(
                    ErrorCode::UnsupportedImageFormat,
                    format!("PNG filter type {} is not defined", other),
                )
            }
        }
        for x in 0..width as usize {
            let p = x * channels;
            let v = match color_type {
                0 => cur[p],
                4 => cur[p],
                2 => {
                    let (r, g, b) = (cur[p] as u32, cur[p + 1] as u32, cur[p + 2] as u32);
                    ((299 * r + 587 * g + 114 * b) / 1000) as u8
                }
                _ => {
                    let (r, g, b) = (cur[p] as u32, cur[p + 1] as u32, cur[p + 2] as u32);
                    ((299 * r + 587 * g + 114 * b) / 1000) as u8
                }
            };
            out.set(x as u32, y as u32, v);
        }
        std::mem::swap(&mut prev, &mut cur);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_renderer_output() {
        let pixels: Vec<u8> = (0..64).map(|i| (i * 4) as u8).collect();
        let png = nayr_render::encode_gray(8, 8, &pixels);
        let c = read_png(&png, 4096).unwrap();
        assert_eq!(c.width, 8);
        assert_eq!(c.px, pixels);
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(read_png(b"not a png", 4096).unwrap_err().code, ErrorCode::UnsupportedImageFormat);
        let png = nayr_render::encode_gray(4, 4, &[0u8; 16]);
        assert_eq!(read_png(&png, 2).unwrap_err().code, ErrorCode::ImageTooLarge);
        assert!(read_png(&png[..20], 4096).is_err());
    }
}
