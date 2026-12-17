//! X25519 (RFC 7748) over Curve25519, 51-bit limb field arithmetic.

pub type Fe = [u64; 5];
const MASK: u64 = (1 << 51) - 1;

fn ld(b: &[u8], i: usize) -> u64 {
    let mut v = [0u8; 8];
    v.copy_from_slice(&b[i..i + 8]);
    u64::from_le_bytes(v)
}

pub fn fe_from_bytes(b: &[u8; 32]) -> Fe {
    [
        ld(b, 0) & MASK,
        (ld(b, 6) >> 3) & MASK,
        (ld(b, 12) >> 6) & MASK,
        (ld(b, 19) >> 1) & MASK,
        (ld(b, 24) >> 12) & MASK,
    ]
}

fn carry(mut h: Fe) -> Fe {
    let mut c = h[0] >> 51;
    h[0] &= MASK;
    h[1] += c;
    c = h[1] >> 51;
    h[1] &= MASK;
    h[2] += c;
    c = h[2] >> 51;
    h[2] &= MASK;
    h[3] += c;
    c = h[3] >> 51;
    h[3] &= MASK;
    h[4] += c;
    c = h[4] >> 51;
    h[4] &= MASK;
    h[0] += c * 19;
    c = h[0] >> 51;
    h[0] &= MASK;
    h[1] += c;
    h
}

pub fn fe_to_bytes(h: &Fe) -> [u8; 32] {
    let mut h = carry(*h);
    // subtract p when the value is >= p
    let mut q = (h[0] + 19) >> 51;
    q = (h[1] + q) >> 51;
    q = (h[2] + q) >> 51;
    q = (h[3] + q) >> 51;
    q = (h[4] + q) >> 51;
    h[0] += 19 * q;
    let mut c = h[0] >> 51;
    h[0] &= MASK;
    h[1] += c;
    c = h[1] >> 51;
    h[1] &= MASK;
    h[2] += c;
    c = h[2] >> 51;
    h[2] &= MASK;
    h[3] += c;
    c = h[3] >> 51;
    h[3] &= MASK;
    h[4] += c;
    h[4] &= MASK;
    let mut out = [0u8; 32];
    let words = [
        h[0] | (h[1] << 51),
        (h[1] >> 13) | (h[2] << 38),
        (h[2] >> 26) | (h[3] << 25),
        (h[3] >> 39) | (h[4] << 12),
    ];
    for (i, w) in words.iter().enumerate() {
        out[8 * i..8 * i + 8].copy_from_slice(&w.to_le_bytes());
    }
    out
}

pub fn fe_add(a: &Fe, b: &Fe) -> Fe {
    let mut r = [0u64; 5];
    for i in 0..5 {
        r[i] = a[i] + b[i];
    }
    r
}

/// a - b, biased by 2p so every limb stays non-negative.
pub fn fe_sub(a: &Fe, b: &Fe) -> Fe {
    const P2: [u64; 5] = [0x000F_FFFF_FFFF_FFDA, 0x000F_FFFF_FFFF_FFFE, 0x000F_FFFF_FFFF_FFFE, 0x000F_FFFF_FFFF_FFFE, 0x000F_FFFF_FFFF_FFFE];
    // Carry both operands first: the bias below is only sufficient when every
    // limb is below 2^52.
    let a = carry(*a);
    let b = carry(*b);
    let mut r = [0u64; 5];
    for i in 0..5 {
        r[i] = a[i] + P2[i] - b[i];
    }
    r
}

pub fn fe_mul(a: &Fe, b: &Fe) -> Fe {
    let a0 = a[0] as u128;
    let a1 = a[1] as u128;
    let a2 = a[2] as u128;
    let a3 = a[3] as u128;
    let a4 = a[4] as u128;
    let b0 = b[0] as u128;
    let b1 = b[1] as u128;
    let b2 = b[2] as u128;
    let b3 = b[3] as u128;
    let b4 = b[4] as u128;
    let b1_19 = b1 * 19;
    let b2_19 = b2 * 19;
    let b3_19 = b3 * 19;
    let b4_19 = b4 * 19;
    let r0 = a0 * b0 + a1 * b4_19 + a2 * b3_19 + a3 * b2_19 + a4 * b1_19;
    let r1 = a0 * b1 + a1 * b0 + a2 * b4_19 + a3 * b3_19 + a4 * b2_19;
    let r2 = a0 * b2 + a1 * b1 + a2 * b0 + a3 * b4_19 + a4 * b3_19;
    let r3 = a0 * b3 + a1 * b2 + a2 * b1 + a3 * b0 + a4 * b4_19;
    let r4 = a0 * b4 + a1 * b3 + a2 * b2 + a3 * b1 + a4 * b0;
    let mut h = [0u64; 5];
    let mut c = (r0 >> 51) as u64;
    h[0] = (r0 as u64) & MASK;
    let t1 = r1 + c as u128;
    c = (t1 >> 51) as u64;
    h[1] = (t1 as u64) & MASK;
    let t2 = r2 + c as u128;
    c = (t2 >> 51) as u64;
    h[2] = (t2 as u64) & MASK;
    let t3 = r3 + c as u128;
    c = (t3 >> 51) as u64;
    h[3] = (t3 as u64) & MASK;
    let t4 = r4 + c as u128;
    c = (t4 >> 51) as u64;
    h[4] = (t4 as u64) & MASK;
    h[0] += c * 19;
    carry(h)
}

pub fn fe_sq(a: &Fe) -> Fe {
    fe_mul(a, a)
}

fn fe_mul_small(a: &Fe, n: u64) -> Fe {
    let mut h = [0u64; 5];
    let mut c: u128 = 0;
    for i in 0..5 {
        let t = (a[i] as u128) * (n as u128) + c;
        h[i] = (t as u64) & MASK;
        c = t >> 51;
    }
    h[0] += (c as u64) * 19;
    carry(h)
}

pub fn fe_invert(a: &Fe) -> Fe {
    // a^(p-2) with p-2 = 2^255 - 21
    let exp: [u64; 4] = [0xFFFF_FFFF_FFFF_FFEB, 0xFFFF_FFFF_FFFF_FFFF, 0xFFFF_FFFF_FFFF_FFFF, 0x7FFF_FFFF_FFFF_FFFF];
    let mut result: Fe = [1, 0, 0, 0, 0];
    let mut base = *a;
    for i in 0..255 {
        if (exp[i / 64] >> (i % 64)) & 1 == 1 {
            result = fe_mul(&result, &base);
        }
        base = fe_sq(&base);
    }
    result
}

fn cswap(swap: u64, a: &mut Fe, b: &mut Fe) {
    let mask = 0u64.wrapping_sub(swap);
    for i in 0..5 {
        let t = mask & (a[i] ^ b[i]);
        a[i] ^= t;
        b[i] ^= t;
    }
}

/// X25519 scalar multiplication (RFC 7748 §5).
pub fn x25519(scalar: &[u8; 32], u: &[u8; 32]) -> [u8; 32] {
    let mut k = *scalar;
    k[0] &= 248;
    k[31] &= 127;
    k[31] |= 64;
    let x1 = fe_from_bytes(u);
    let mut x2: Fe = [1, 0, 0, 0, 0];
    let mut z2: Fe = [0; 5];
    let mut x3 = x1;
    let mut z3: Fe = [1, 0, 0, 0, 0];
    let mut swap = 0u64;
    for t in (0..255).rev() {
        let kt = ((k[t / 8] >> (t % 8)) & 1) as u64;
        swap ^= kt;
        cswap(swap, &mut x2, &mut x3);
        cswap(swap, &mut z2, &mut z3);
        swap = kt;
        let a = fe_add(&x2, &z2);
        let aa = fe_sq(&a);
        let b = fe_sub(&x2, &z2);
        let bb = fe_sq(&b);
        let e = fe_sub(&aa, &bb);
        let c = fe_add(&x3, &z3);
        let d = fe_sub(&x3, &z3);
        let da = fe_mul(&d, &a);
        let cb = fe_mul(&c, &b);
        x3 = fe_sq(&fe_add(&da, &cb));
        z3 = fe_mul(&x1, &fe_sq(&fe_sub(&da, &cb)));
        x2 = fe_mul(&aa, &bb);
        z2 = fe_mul(&e, &fe_add(&aa, &fe_mul_small(&e, 121665)));
    }
    cswap(swap, &mut x2, &mut x3);
    cswap(swap, &mut z2, &mut z3);
    let inv = fe_invert(&z2);
    fe_to_bytes(&fe_mul(&x2, &inv))
}

pub fn public_key(secret: &[u8; 32]) -> [u8; 32] {
    let mut base = [0u8; 32];
    base[0] = 9;
    x25519(secret, &base)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h32(s: &str) -> [u8; 32] {
        let v: Vec<u8> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect();
        let mut a = [0u8; 32];
        a.copy_from_slice(&v);
        a
    }

    #[test]
    fn rfc7748_scalar_mult_vectors() {
        let k = h32("a546e36bf0527c9d3b16154b82465edd62144c0ac1fc5a18506a2244ba449ac4");
        let u = h32("e6db6867583030db3594c1a424b15f7c726624ec26b3353b10a903a6d0ab1c4c");
        assert_eq!(
            x25519(&k, &u).to_vec(),
            h32("c3da55379de9c6908e94ea4df28d084f32eccf03491c71f754b4075577a28552").to_vec()
        );
        let k2 = h32("4b66e9d4d1b4673c5ad22691957d6af5c11b6421e0ea01d42ca4169e7918ba0d");
        let u2 = h32("e5210f12786811d3f4b7959d0538ae2c31dbe7106fc03c3efc4cd549c715a493");
        assert_eq!(
            x25519(&k2, &u2).to_vec(),
            h32("95cbde9476e8907d7aade45cb4b873f88b595a68799fa152e6f8f7647aac7957").to_vec()
        );
    }

    #[test]
    fn rfc7748_diffie_hellman() {
        let a = h32("77076d0a7318a57d3c16c17251b26645df4c2f87ebc0992ab177fba51db92c2a");
        let b = h32("5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb");
        let ap = public_key(&a);
        let bp = public_key(&b);
        assert_eq!(ap.to_vec(), h32("8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a").to_vec());
        assert_eq!(bp.to_vec(), h32("de9edb7d7b7dc1b4d35b61c2ece435373f8343c85b78674dadfc7e146f882b4f").to_vec());
        let s1 = x25519(&a, &bp);
        let s2 = x25519(&b, &ap);
        assert_eq!(s1, s2);
        assert_eq!(s1.to_vec(), h32("4a5d9d5ba4ce2de1728e3bf480350f25e07e21c947d19e3376f09b3c1e161742").to_vec());
    }

    #[test]
    fn field_roundtrip() {
        let mut b = [0u8; 32];
        for (i, v) in b.iter_mut().enumerate() {
            *v = (i as u8).wrapping_mul(7).wrapping_add(3);
        }
        b[31] &= 0x7f;
        let fe = fe_from_bytes(&b);
        assert_eq!(fe_to_bytes(&fe), b);
        // a * a^-1 = 1
        let inv = fe_invert(&fe);
        let one = fe_mul(&fe, &inv);
        assert_eq!(fe_to_bytes(&one)[0], 1);
        assert!(fe_to_bytes(&one)[1..].iter().all(|&x| x == 0));
    }
}
