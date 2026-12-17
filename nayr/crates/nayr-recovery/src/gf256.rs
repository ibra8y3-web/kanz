//! GF(2^8) arithmetic, primitive polynomial x^8 + x^4 + x^3 + x^2 + 1 (0x11D),
//! generator alpha = 2. This is the field used by the NAYR error-correction
//! profile; the choice is recorded in visual-spec/profiles/nvfg-static-1.md.

#[derive(Debug, Clone)]
pub struct Gf256 {
    exp: [u8; 512],
    log: [u8; 256],
}

impl Default for Gf256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Gf256 {
    pub fn new() -> Self {
        let mut exp = [0u8; 512];
        let mut log = [0u8; 256];
        let mut x: u8 = 1;
        for i in 0..255usize {
            exp[i] = x;
            log[x as usize] = i as u8;
            // multiply by alpha (2) modulo 0x11D
            let mut v = x as u16;
            v <<= 1;
            if v & 0x100 != 0 {
                v ^= 0x11D;
            }
            x = v as u8;
        }
        for i in 255..512usize {
            exp[i] = exp[i - 255];
        }
        Gf256 { exp, log }
    }

    #[inline]
    pub fn mul(&self, a: u8, b: u8) -> u8 {
        if a == 0 || b == 0 {
            0
        } else {
            self.exp[self.log[a as usize] as usize + self.log[b as usize] as usize]
        }
    }

    #[inline]
    pub fn div(&self, a: u8, b: u8) -> u8 {
        debug_assert!(b != 0);
        if a == 0 {
            0
        } else {
            let la = self.log[a as usize] as i32;
            let lb = self.log[b as usize] as i32;
            self.exp[((la - lb + 255) % 255) as usize]
        }
    }

    #[inline]
    pub fn pow_alpha(&self, e: i32) -> u8 {
        let m = ((e % 255) + 255) % 255;
        self.exp[m as usize]
    }

    #[inline]
    pub fn inv(&self, a: u8) -> u8 {
        debug_assert!(a != 0);
        self.exp[255 - self.log[a as usize] as usize]
    }

    /// Horner evaluation of a polynomial given highest-degree-first coefficients.
    pub fn eval(&self, poly: &[u8], x: u8) -> u8 {
        let mut acc = 0u8;
        for &c in poly {
            acc = self.mul(acc, x) ^ c;
        }
        acc
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn field_axioms() {
        let g = Gf256::new();
        // exp/log round trip
        for i in 0..255usize {
            assert_eq!(g.log[g.exp[i] as usize] as usize, i);
        }
        // alpha^255 = 1
        assert_eq!(g.pow_alpha(255), 1);
        // commutativity and identity
        for a in 0..=255u8 {
            assert_eq!(g.mul(a, 1), a);
            assert_eq!(g.mul(a, 0), 0);
            if a != 0 {
                assert_eq!(g.mul(a, g.inv(a)), 1);
            }
            for b in [1u8, 2, 3, 7, 128, 255] {
                assert_eq!(g.mul(a, b), g.mul(b, a));
            }
        }
        // distributivity spot check
        let (a, b, c) = (17u8, 99u8, 200u8);
        assert_eq!(g.mul(a, b ^ c), g.mul(a, b) ^ g.mul(a, c));
    }

    #[test]
    fn eval_matches_manual() {
        let g = Gf256::new();
        // p(x) = 3x^2 + 5x + 7
        let p = [3u8, 5, 7];
        let x = 9u8;
        let expect = g.mul(3, g.mul(x, x)) ^ g.mul(5, x) ^ 7;
        assert_eq!(g.eval(&p, x), expect);
    }
}
