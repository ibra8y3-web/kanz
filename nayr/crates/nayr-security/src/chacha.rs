//! ChaCha20 (RFC 8439 §2.3) and the ChaCha20-Poly1305 AEAD (§2.8).

fn quarter(s: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    s[a] = s[a].wrapping_add(s[b]);
    s[d] ^= s[a];
    s[d] = s[d].rotate_left(16);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] ^= s[c];
    s[b] = s[b].rotate_left(12);
    s[a] = s[a].wrapping_add(s[b]);
    s[d] ^= s[a];
    s[d] = s[d].rotate_left(8);
    s[c] = s[c].wrapping_add(s[d]);
    s[b] ^= s[c];
    s[b] = s[b].rotate_left(7);
}

pub fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    let mut state = [0u32; 16];
    state[0] = 0x6170_7865;
    state[1] = 0x3320_646e;
    state[2] = 0x7962_2d32;
    state[3] = 0x6b20_6574;
    for i in 0..8 {
        state[4 + i] = u32::from_le_bytes([key[4 * i], key[4 * i + 1], key[4 * i + 2], key[4 * i + 3]]);
    }
    state[12] = counter;
    for i in 0..3 {
        state[13 + i] = u32::from_le_bytes([nonce[4 * i], nonce[4 * i + 1], nonce[4 * i + 2], nonce[4 * i + 3]]);
    }
    let mut w = state;
    for _ in 0..10 {
        quarter(&mut w, 0, 4, 8, 12);
        quarter(&mut w, 1, 5, 9, 13);
        quarter(&mut w, 2, 6, 10, 14);
        quarter(&mut w, 3, 7, 11, 15);
        quarter(&mut w, 0, 5, 10, 15);
        quarter(&mut w, 1, 6, 11, 12);
        quarter(&mut w, 2, 7, 8, 13);
        quarter(&mut w, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        out[4 * i..4 * i + 4].copy_from_slice(&w[i].wrapping_add(state[i]).to_le_bytes());
    }
    out
}

pub fn chacha20_xor(key: &[u8; 32], counter: u32, nonce: &[u8; 12], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut ctr = counter;
    for chunk in data.chunks(64) {
        let block = chacha20_block(key, ctr, nonce);
        for (i, b) in chunk.iter().enumerate() {
            out.push(b ^ block[i]);
        }
        ctr = ctr.wrapping_add(1);
    }
    out
}

/// Poly1305 one-time authenticator (RFC 8439 §2.5).
///
/// Five 26-bit limbs with 64-bit intermediates. The radix is chosen so the
/// wraparound factor is exactly 5 (2^130 = 5 mod p), which keeps the reduction
/// simple enough to check by hand.
pub fn poly1305(key: &[u8; 32], msg: &[u8]) -> [u8; 16] {
    const M26: u64 = 0x3ff_ffff;
    let ld = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as u64;
    let (t0, t1, t2, t3) = (ld(key, 0), ld(key, 4), ld(key, 8), ld(key, 12));
    let r0 = t0 & M26;
    let r1 = ((t0 >> 26) | (t1 << 6)) & 0x3ff_ff03;
    let r2 = ((t1 >> 20) | (t2 << 12)) & 0x3ff_c0ff;
    let r3 = ((t2 >> 14) | (t3 << 18)) & 0x3f0_3fff;
    let r4 = (t3 >> 8) & 0x00f_ffff;
    let s1 = r1 * 5;
    let s2 = r2 * 5;
    let s3 = r3 * 5;
    let s4 = r4 * 5;

    let (mut h0, mut h1, mut h2, mut h3, mut h4) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for chunk in msg.chunks(16) {
        let mut block = [0u8; 16];
        block[..chunk.len()].copy_from_slice(chunk);
        // A full block carries its padding bit above byte 15 (bit 128); a short
        // final block carries it as a 0x01 byte right after the data.
        let hibit: u64 = if chunk.len() == 16 {
            1 << 24
        } else {
            block[chunk.len()] = 1;
            0
        };
        h0 += ld(&block, 0) & M26;
        h1 += (ld(&block, 3) >> 2) & M26;
        h2 += (ld(&block, 6) >> 4) & M26;
        h3 += (ld(&block, 9) >> 6) & M26;
        h4 += (ld(&block, 12) >> 8) | hibit;

        let d0 = h0 * r0 + h1 * s4 + h2 * s3 + h3 * s2 + h4 * s1;
        let mut d1 = h0 * r1 + h1 * r0 + h2 * s4 + h3 * s3 + h4 * s2;
        let mut d2 = h0 * r2 + h1 * r1 + h2 * r0 + h3 * s4 + h4 * s3;
        let mut d3 = h0 * r3 + h1 * r2 + h2 * r1 + h3 * r0 + h4 * s4;
        let mut d4 = h0 * r4 + h1 * r3 + h2 * r2 + h3 * r1 + h4 * r0;

        let mut c = d0 >> 26;
        h0 = d0 & M26;
        d1 += c;
        c = d1 >> 26;
        h1 = d1 & M26;
        d2 += c;
        c = d2 >> 26;
        h2 = d2 & M26;
        d3 += c;
        c = d3 >> 26;
        h3 = d3 & M26;
        d4 += c;
        c = d4 >> 26;
        h4 = d4 & M26;
        h0 += c * 5;
        c = h0 >> 26;
        h0 &= M26;
        h1 += c;
    }

    // Full carry, then subtract p while the value is still >= p. Two passes are
    // enough: every limb is < 2^26 after the carry and the lazy reduction can
    // leave at most one extra multiple of p.
    let mut h = [h0, h1, h2, h3, h4];
    for _ in 0..2 {
        let mut c = h[0] >> 26;
        h[0] &= M26;
        h[1] += c;
        c = h[1] >> 26;
        h[1] &= M26;
        h[2] += c;
        c = h[2] >> 26;
        h[2] &= M26;
        h[3] += c;
        c = h[3] >> 26;
        h[3] &= M26;
        h[4] += c;
        c = h[4] >> 26;
        h[4] &= M26;
        h[0] += c * 5;
    }
    const P: [u64; 5] = [0x3ff_fffb, 0x3ff_ffff, 0x3ff_ffff, 0x3ff_ffff, 0x3ff_ffff];
    for _ in 0..2 {
        let mut t = h;
        let mut borrow: i64 = 0;
        for i in 0..5 {
            let d = t[i] as i64 - P[i] as i64 - borrow;
            if d < 0 {
                t[i] = (d + (1 << 26)) as u64;
                borrow = 1;
            } else {
                t[i] = d as u64;
                borrow = 0;
            }
        }
        if borrow == 0 {
            h = t;
        }
    }
    let (h0, h1, h2, h3, h4) = (h[0], h[1], h[2], h[3], h[4]);

    // h mod 2^128
    let w0 = (h0 | (h1 << 26)) & 0xffff_ffff;
    let w1 = ((h1 >> 6) | (h2 << 20)) & 0xffff_ffff;
    let w2 = ((h2 >> 12) | (h3 << 14)) & 0xffff_ffff;
    let w3 = ((h3 >> 18) | (h4 << 8)) & 0xffff_ffff;

    let pad = |i: usize| ld(key, 16 + i);
    let mut f = w0 + pad(0);
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&(f as u32).to_le_bytes());
    f = w1 + pad(4) + (f >> 32);
    out[4..8].copy_from_slice(&(f as u32).to_le_bytes());
    f = w2 + pad(8) + (f >> 32);
    out[8..12].copy_from_slice(&(f as u32).to_le_bytes());
    f = w3 + pad(12) + (f >> 32);
    out[12..16].copy_from_slice(&(f as u32).to_le_bytes());
    out
}

fn pad16(out: &mut Vec<u8>, len: usize) {
    if len % 16 != 0 {
        out.extend(std::iter::repeat(0u8).take(16 - len % 16));
    }
}

pub fn aead_seal(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], plaintext: &[u8]) -> Vec<u8> {
    let otk = chacha20_block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&otk[..32]);
    let mut ct = chacha20_xor(key, 1, nonce, plaintext);
    let mut mac_data = Vec::new();
    mac_data.extend_from_slice(aad);
    pad16(&mut mac_data, aad.len());
    mac_data.extend_from_slice(&ct);
    pad16(&mut mac_data, ct.len());
    mac_data.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_data.extend_from_slice(&(ct.len() as u64).to_le_bytes());
    let tag = poly1305(&poly_key, &mac_data);
    ct.extend_from_slice(&tag);
    ct
}

pub fn aead_open(key: &[u8; 32], nonce: &[u8; 12], aad: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
    if sealed.len() < 16 {
        return None;
    }
    let (ct, tag) = sealed.split_at(sealed.len() - 16);
    let otk = chacha20_block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&otk[..32]);
    let mut mac_data = Vec::new();
    mac_data.extend_from_slice(aad);
    pad16(&mut mac_data, aad.len());
    mac_data.extend_from_slice(ct);
    pad16(&mut mac_data, ct.len());
    mac_data.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_data.extend_from_slice(&(ct.len() as u64).to_le_bytes());
    let expect = poly1305(&poly_key, &mac_data);
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= expect[i] ^ tag[i];
    }
    if diff != 0 {
        return None;
    }
    Some(chacha20_xor(key, 1, nonce, ct))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }
    fn arr32(s: &str) -> [u8; 32] {
        let v = hex(s);
        let mut a = [0u8; 32];
        a.copy_from_slice(&v);
        a
    }
    fn arr12(s: &str) -> [u8; 12] {
        let v = hex(s);
        let mut a = [0u8; 12];
        a.copy_from_slice(&v);
        a
    }

    #[test]
    fn chacha20_rfc8439_block() {
        let key = arr32("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
        let nonce = arr12("000000090000004a00000000");
        assert_eq!(
            chacha20_block(&key, 1, &nonce).to_vec(),
            hex("10f1e7e4d13b5915500fdd1fa32071c4c7d1f4c733c068030422aa9ac3d46c4ed2826446079faa0914c2d705d98b02a2b5129cd1de164eb9cbd083e8a2503c4e")
        );
    }

    #[test]
    fn poly1305_rfc8439() {
        let key = arr32("85d6be7857556d337f4452fe42d506a80103808afb0db2fd4abff6af4149f51b");
        assert_eq!(
            poly1305(&key, b"Cryptographic Forum Research Group").to_vec(),
            hex("a8061dc1305136c6c22b8baf0c0127a9")
        );
    }

    #[test]
    fn aead_rfc8439_vector() {
        let key = arr32("808182838485868788898a8b8c8d8e8f909192939495969798999a9b9c9d9e9f");
        let nonce = arr12("070000004041424344454647");
        let aad = hex("50515253c0c1c2c3c4c5c6c7");
        let pt = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.".to_vec();
        let sealed = aead_seal(&key, &nonce, &aad, &pt);
        assert_eq!(sealed[sealed.len() - 16..].to_vec(), hex("1ae10b594f09e26a7e902ecbd0600691"));
        assert_eq!(aead_open(&key, &nonce, &aad, &sealed).unwrap(), pt);
        for pos in [0usize, 5, sealed.len() - 1] {
            let mut bad = sealed.clone();
            bad[pos] ^= 1;
            assert!(aead_open(&key, &nonce, &aad, &bad).is_none());
        }
        let mut bad_aad = aad.clone();
        bad_aad[0] ^= 1;
        assert!(aead_open(&key, &nonce, &bad_aad, &sealed).is_none());
    }
}
