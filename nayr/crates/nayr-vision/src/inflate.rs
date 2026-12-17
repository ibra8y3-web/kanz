//! DEFLATE (RFC 1951) decoder, used to read PNG image data.
//!
//! Handles stored, fixed-Huffman and dynamic-Huffman blocks, which covers every
//! PNG produced by real encoders. Kept in-tree so image loading needs no
//! third-party crate.

pub struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        BitReader { data, pos: 0, bit: 0 }
    }

    pub fn bit(&mut self) -> Option<u32> {
        if self.pos >= self.data.len() {
            return None;
        }
        let b = (self.data[self.pos] >> self.bit) & 1;
        self.bit += 1;
        if self.bit == 8 {
            self.bit = 0;
            self.pos += 1;
        }
        Some(b as u32)
    }

    pub fn bits(&mut self, n: u32) -> Option<u32> {
        let mut v = 0u32;
        for i in 0..n {
            v |= self.bit()? << i;
        }
        Some(v)
    }

    pub fn align(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.pos += 1;
        }
    }

    pub fn read_bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        if self.bit != 0 {
            return None;
        }
        if self.pos + n > self.data.len() {
            return None;
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Some(s)
    }
}

struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Huffman {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offs[l as usize] as usize] = sym as u16;
                offs[l as usize] += 1;
            }
        }
        Huffman { counts, symbols }
    }

    fn decode(&self, br: &mut BitReader) -> Option<u16> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..16 {
            code |= br.bit()? as i32;
            let count = self.counts[len] as i32;
            if code - first < count {
                return self.symbols.get((index + (code - first)) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195,
    227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073,
    4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13,
];

fn codes(lit: &Huffman, dist: &Huffman, br: &mut BitReader, out: &mut Vec<u8>, limit: usize) -> Option<()> {
    loop {
        let sym = lit.decode(br)?;
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return Some(()),
            257..=285 => {
                let i = (sym - 257) as usize;
                let len = LEN_BASE[i] as usize + br.bits(LEN_EXTRA[i] as u32)? as usize;
                let dsym = dist.decode(br)? as usize;
                if dsym >= 30 {
                    return None;
                }
                let d = DIST_BASE[dsym] as usize + br.bits(DIST_EXTRA[dsym] as u32)? as usize;
                if d > out.len() {
                    return None;
                }
                let start = out.len() - d;
                for k in 0..len {
                    let b = out[start + k];
                    out.push(b);
                }
            }
            _ => return None,
        }
        if out.len() > limit {
            return None;
        }
    }
}

/// Inflate a raw DEFLATE stream (no zlib header).
pub fn inflate_deflate(data: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    let mut br = BitReader::new(data);
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = br.bits(1).ok_or("unexpected end of deflate stream")?;
        let btype = br.bits(2).ok_or("unexpected end of deflate stream")?;
        match btype {
            0 => {
                br.align();
                let len = br.bits(16).ok_or("truncated stored block")? as usize;
                let nlen = br.bits(16).ok_or("truncated stored block")? as usize;
                if len != (!nlen & 0xFFFF) {
                    return Err("stored block length check failed".into());
                }
                let bytes = br.read_bytes(len).ok_or("truncated stored block data")?;
                out.extend_from_slice(bytes);
            }
            1 => {
                let mut lengths = [0u8; 288];
                for (i, l) in lengths.iter_mut().enumerate() {
                    *l = match i {
                        0..=143 => 8,
                        144..=255 => 9,
                        256..=279 => 7,
                        _ => 8,
                    };
                }
                let lit = Huffman::new(&lengths);
                let dist = Huffman::new(&[5u8; 30]);
                codes(&lit, &dist, &mut br, &mut out, limit).ok_or("invalid fixed-Huffman data")?;
            }
            2 => {
                let hlit = br.bits(5).ok_or("truncated dynamic header")? as usize + 257;
                let hdist = br.bits(5).ok_or("truncated dynamic header")? as usize + 1;
                let hclen = br.bits(4).ok_or("truncated dynamic header")? as usize + 4;
                if hlit > 288 || hdist > 32 {
                    return Err("dynamic header counts out of range".into());
                }
                const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let mut cl = [0u8; 19];
                for i in 0..hclen {
                    cl[ORDER[i]] = br.bits(3).ok_or("truncated code-length code")? as u8;
                }
                let clh = Huffman::new(&cl);
                let mut lengths = vec![0u8; hlit + hdist];
                let mut i = 0usize;
                while i < lengths.len() {
                    let sym = clh.decode(&mut br).ok_or("bad code-length symbol")?;
                    match sym {
                        0..=15 => {
                            lengths[i] = sym as u8;
                            i += 1;
                        }
                        16 => {
                            if i == 0 {
                                return Err("repeat with no previous length".into());
                            }
                            let prev = lengths[i - 1];
                            let n = 3 + br.bits(2).ok_or("truncated repeat")? as usize;
                            for _ in 0..n {
                                if i >= lengths.len() {
                                    return Err("repeat overruns length table".into());
                                }
                                lengths[i] = prev;
                                i += 1;
                            }
                        }
                        17 | 18 => {
                            let n = if sym == 17 {
                                3 + br.bits(3).ok_or("truncated repeat")? as usize
                            } else {
                                11 + br.bits(7).ok_or("truncated repeat")? as usize
                            };
                            for _ in 0..n {
                                if i >= lengths.len() {
                                    return Err("repeat overruns length table".into());
                                }
                                lengths[i] = 0;
                                i += 1;
                            }
                        }
                        _ => return Err("invalid code-length symbol".into()),
                    }
                }
                let lit = Huffman::new(&lengths[..hlit]);
                let dist = Huffman::new(&lengths[hlit..]);
                codes(&lit, &dist, &mut br, &mut out, limit).ok_or("invalid dynamic-Huffman data")?;
            }
            _ => return Err("reserved block type".into()),
        }
        if out.len() > limit {
            return Err("inflated data exceeds limit".into());
        }
        if last == 1 {
            break;
        }
    }
    Ok(out)
}

/// Inflate a zlib stream (RFC 1950): 2-byte header, deflate data, Adler-32.
pub fn inflate_zlib(data: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    if data.len() < 6 {
        return Err("zlib stream too short".into());
    }
    let cmf = data[0];
    let flg = data[1];
    if cmf & 0x0F != 8 {
        return Err("unsupported zlib compression method".into());
    }
    if ((cmf as u32) * 256 + flg as u32) % 31 != 0 {
        return Err("zlib header check failed".into());
    }
    if flg & 0x20 != 0 {
        return Err("zlib preset dictionary is not supported".into());
    }
    let body = &data[2..data.len() - 4];
    let out = inflate_deflate(body, limit)?;
    let stored = u32::from_be_bytes([
        data[data.len() - 4],
        data[data.len() - 3],
        data[data.len() - 2],
        data[data.len() - 1],
    ]);
    if nayr_render::adler32(&out) != stored {
        return Err("zlib Adler-32 mismatch".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_stream_from_the_renderer_writer() {
        let png = nayr_render::encode_gray(4, 3, &[0u8; 12]);
        // IDAT payload starts after signature(8)+len(4)+type(4)
        let idat_len = u32::from_be_bytes([png[33], png[34], png[35], png[36]]) as usize;
        assert_eq!(&png[37..41], b"IDAT");
        let idat = &png[41..41 + idat_len];
        let out = inflate_zlib(idat, 1 << 20).unwrap();
        assert_eq!(out.len(), 3 * (1 + 4));
        assert!(out.iter().all(|&b| b == 0));
    }

    #[test]
    fn rejects_garbage() {
        assert!(inflate_deflate(&[0xFF, 0xFF, 0xFF, 0xFF], 1024).is_err());
        assert!(inflate_zlib(&[0x78, 0x01], 1024).is_err());
        assert!(inflate_zlib(&[0x00, 0x00, 0, 0, 0, 0], 1024).is_err());
    }
}
