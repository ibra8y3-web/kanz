//! Systematic Reed-Solomon over GF(256), errors-only decoding.
//!
//! Parameters (recorded per profile, see visual-spec/profiles/):
//!   * field GF(256), primitive polynomial 0x11D, alpha = 2;
//!   * generator polynomial g(x) = prod_{i=0..nsym-1} (x - alpha^i);
//!   * codeword = data || parity, data first (highest degrees first);
//!   * correction capacity t = nsym / 2 byte errors per block.
//!
//! Decoding: syndromes -> Berlekamp-Massey (error locator) -> Chien search
//! (positions) -> magnitudes solved from the syndrome Vandermonde system ->
//! full re-check that every syndrome is now zero. A block that cannot be
//! corrected returns `ECC_UNCORRECTABLE`; it is never silently passed through.

use crate::gf256::Gf256;
use nayr_core::{err, ErrorCode, NayrResult};

#[derive(Debug, Clone)]
pub struct ReedSolomon {
    gf: Gf256,
    nsym: usize,
    generator: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeReport {
    pub corrected_errors: usize,
}

impl ReedSolomon {
    pub fn new(nsym: usize) -> NayrResult<ReedSolomon> {
        if nsym == 0 || nsym >= 255 || nsym % 2 != 0 {
            return err(
                ErrorCode::EccInvalidParameters,
                format!("parity length {} must be even and in 2..=254", nsym),
            );
        }
        let gf = Gf256::new();
        // g(x) = prod (x - alpha^i), built highest-degree-first.
        let mut generator = vec![1u8];
        for i in 0..nsym {
            let mut next = vec![0u8; generator.len() + 1];
            let root = gf.pow_alpha(i as i32);
            for (j, &c) in generator.iter().enumerate() {
                next[j] ^= c;
                next[j + 1] ^= gf.mul(c, root);
            }
            generator = next;
        }
        Ok(ReedSolomon { gf, nsym, generator })
    }

    pub fn nsym(&self) -> usize {
        self.nsym
    }

    pub fn max_correctable(&self) -> usize {
        self.nsym / 2
    }

    /// Encode `data` and return the full codeword (data || parity).
    pub fn encode(&self, data: &[u8]) -> NayrResult<Vec<u8>> {
        let n = data.len() + self.nsym;
        if n > 255 {
            return err(
                ErrorCode::EccInvalidParameters,
                format!("codeword length {} exceeds 255", n),
            );
        }
        let mut out = Vec::with_capacity(n);
        out.extend_from_slice(data);
        out.extend(std::iter::repeat(0u8).take(self.nsym));
        // polynomial long division of data*x^nsym by g(x)
        for i in 0..data.len() {
            let coef = out[i];
            if coef != 0 {
                for j in 0..self.generator.len() {
                    out[i + j] ^= self.gf.mul(self.generator[j], coef);
                }
            }
        }
        let parity: Vec<u8> = out[data.len()..].to_vec();
        let mut cw = data.to_vec();
        cw.extend_from_slice(&parity);
        Ok(cw)
    }

    fn syndromes(&self, cw: &[u8]) -> Vec<u8> {
        (0..self.nsym).map(|i| self.gf.eval(cw, self.gf.pow_alpha(i as i32))).collect()
    }

    /// Correct `cw` in place. Returns how many byte errors were repaired.
    pub fn decode(&self, cw: &mut [u8]) -> NayrResult<DecodeReport> {
        let n = cw.len();
        if n > 255 || n <= self.nsym {
            return err(ErrorCode::EccInvalidParameters, format!("codeword length {} invalid", n));
        }
        let s = self.syndromes(cw);
        if s.iter().all(|&x| x == 0) {
            return Ok(DecodeReport { corrected_errors: 0 });
        }

        // --- Berlekamp-Massey, fcr = 0 --------------------------------
        let mut lambda = vec![1u8];
        let mut b_poly = vec![1u8];
        let mut l = 0usize;
        let mut m = 1usize;
        let mut b = 1u8;
        for k in 0..self.nsym {
            let mut d = s[k];
            for i in 1..=l {
                if i < lambda.len() {
                    d ^= self.gf.mul(lambda[i], s[k - i]);
                }
            }
            if d == 0 {
                m += 1;
                continue;
            }
            let coef = self.gf.div(d, b);
            let t = lambda.clone();
            if lambda.len() < b_poly.len() + m {
                lambda.resize(b_poly.len() + m, 0);
            }
            for (i, &bp) in b_poly.iter().enumerate() {
                lambda[i + m] ^= self.gf.mul(coef, bp);
            }
            if 2 * l <= k {
                l = k + 1 - l;
                b_poly = t;
                b = d;
                m = 1;
            } else {
                m += 1;
            }
        }
        while lambda.len() > 1 && *lambda.last().unwrap() == 0 {
            lambda.pop();
        }
        let degree = lambda.len() - 1;
        if degree == 0 || degree * 2 > self.nsym {
            return err(ErrorCode::EccUncorrectable, "error locator degree is not correctable");
        }

        // --- Chien search: positions with Lambda(1/X) = 0 --------------
        let mut positions: Vec<usize> = Vec::new();
        let mut locators: Vec<u8> = Vec::new();
        for i in 0..n {
            // byte at index i carries degree n-1-i, so X = alpha^(n-1-i)
            let x = self.gf.pow_alpha((n - 1 - i) as i32);
            let xinv = self.gf.inv(x);
            let mut acc = 0u8;
            let mut xp = 1u8; // xinv^k
            for &c in lambda.iter() {
                acc ^= self.gf.mul(c, xp);
                xp = self.gf.mul(xp, xinv);
            }
            if acc == 0 {
                positions.push(i);
                locators.push(x);
            }
        }
        if positions.len() != degree {
            return err(
                ErrorCode::EccUncorrectable,
                format!("found {} error positions for locator degree {}", positions.len(), degree),
            );
        }

        // --- magnitudes from the syndrome Vandermonde system ----------
        // S_i = sum_j e_j * X_j^i  for i = 0..t-1
        let t = positions.len();
        let mut a = vec![vec![0u8; t + 1]; t];
        for i in 0..t {
            for j in 0..t {
                a[i][j] = self.gf.pow_alpha(((n - 1 - positions[j]) as i32) * (i as i32));
            }
            a[i][t] = s[i];
        }
        let mags = match solve(&self.gf, a, t) {
            Some(m) => m,
            None => return err(ErrorCode::EccUncorrectable, "syndrome system is singular"),
        };
        for (k, &pos) in positions.iter().enumerate() {
            cw[pos] ^= mags[k];
        }

        // --- verify -----------------------------------------------------
        let after = self.syndromes(cw);
        if after.iter().any(|&x| x != 0) {
            return err(ErrorCode::EccUncorrectable, "residual syndromes after correction");
        }
        Ok(DecodeReport { corrected_errors: t })
    }
}

/// Gauss-Jordan elimination over GF(256) for an augmented t x (t+1) matrix.
fn solve(gf: &Gf256, mut a: Vec<Vec<u8>>, t: usize) -> Option<Vec<u8>> {
    for col in 0..t {
        let mut pivot = None;
        for row in col..t {
            if a[row][col] != 0 {
                pivot = Some(row);
                break;
            }
        }
        let pivot = pivot?;
        a.swap(col, pivot);
        let inv = gf.inv(a[col][col]);
        for j in col..=t {
            a[col][j] = gf.mul(a[col][j], inv);
        }
        for row in 0..t {
            if row != col && a[row][col] != 0 {
                let f = a[row][col];
                for j in col..=t {
                    a[row][j] ^= gf.mul(f, a[col][j]);
                }
            }
        }
    }
    Some((0..t).map(|i| a[i][t]).collect())
}

/// Encode `data` split into `blocks` equal-size interleaved blocks.
/// Layout: block b occupies bytes [b*chunk .. (b+1)*chunk) of the data area,
/// with its parity appended after the whole data area. A symbol-layer
/// permutation spreads physical damage across blocks (see nayr-geometry).
pub fn encode_blocks(data: &[u8], blocks: usize, nsym: usize) -> NayrResult<Vec<u8>> {
    let rs = ReedSolomon::new(nsym)?;
    if blocks == 0 || data.len() % blocks != 0 {
        return err(ErrorCode::EccInvalidParameters, "data length must divide evenly by block count");
    }
    let chunk = data.len() / blocks;
    let mut parity = Vec::with_capacity(blocks * nsym);
    for b in 0..blocks {
        let cw = rs.encode(&data[b * chunk..(b + 1) * chunk])?;
        parity.extend_from_slice(&cw[chunk..]);
    }
    let mut out = data.to_vec();
    out.extend_from_slice(&parity);
    Ok(out)
}

/// Reverse of [`encode_blocks`]: correct each block in place.
pub fn decode_blocks(codeword: &mut [u8], blocks: usize, nsym: usize) -> NayrResult<usize> {
    let rs = ReedSolomon::new(nsym)?;
    if blocks == 0 {
        return err(ErrorCode::EccInvalidParameters, "block count must be > 0");
    }
    let total_parity = blocks * nsym;
    if codeword.len() <= total_parity {
        return err(ErrorCode::EccInvalidParameters, "codeword shorter than its parity");
    }
    let chunk = (codeword.len() - total_parity) / blocks;
    let mut corrected = 0;
    let mut data_area = Vec::with_capacity(chunk * blocks);
    let mut parity_area = Vec::with_capacity(total_parity);
    for b in 0..blocks {
        let mut block: Vec<u8> = codeword[b * chunk..(b + 1) * chunk].to_vec();
        block.extend_from_slice(&codeword[chunk * blocks + b * nsym..chunk * blocks + (b + 1) * nsym]);
        let rep = rs.decode(&mut block)?;
        corrected += rep.corrected_errors;
        data_area.extend_from_slice(&block[..chunk]);
        parity_area.extend_from_slice(&block[chunk..]);
    }
    data_area.extend_from_slice(&parity_area);
    codeword.copy_from_slice(&data_area);
    Ok(corrected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generator_roots() {
        let rs = ReedSolomon::new(10).unwrap();
        for i in 0..10 {
            assert_eq!(rs.gf.eval(&rs.generator, rs.gf.pow_alpha(i)), 0, "root {}", i);
        }
    }

    #[test]
    fn clean_codeword_has_zero_syndromes() {
        let rs = ReedSolomon::new(16).unwrap();
        let data: Vec<u8> = (0..100u32).map(|i| (i * 7 % 256) as u8).collect();
        let mut cw = rs.encode(&data).unwrap();
        assert_eq!(cw.len(), 116);
        let rep = rs.decode(&mut cw).unwrap();
        assert_eq!(rep.corrected_errors, 0);
        assert_eq!(&cw[..100], &data[..]);
    }

    #[test]
    fn corrects_up_to_capacity() {
        let rs = ReedSolomon::new(16).unwrap();
        let data: Vec<u8> = (0..120u32).map(|i| (i * 31 % 251) as u8).collect();
        let cw = rs.encode(&data).unwrap();
        // deterministic pseudo-random error positions
        let mut seed = 0x12345678u32;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed
        };
        for t in 1..=8usize {
            for _trial in 0..20 {
                let mut damaged = cw.clone();
                let mut used = std::collections::BTreeSet::new();
                while used.len() < t {
                    used.insert((next() as usize) % damaged.len());
                }
                for &p in used.iter() {
                    damaged[p] ^= (next() as u8) | 1;
                }
                let mut work = damaged.clone();
                let rep = rs.decode(&mut work).unwrap_or_else(|e| panic!("t={} failed: {}", t, e));
                assert_eq!(rep.corrected_errors, t);
                assert_eq!(work, cw, "t={} did not restore codeword", t);
            }
        }
    }

    #[test]
    fn beyond_capacity_is_reported_not_guessed() {
        let rs = ReedSolomon::new(8).unwrap(); // corrects 4
        let data: Vec<u8> = (0..40u32).map(|i| (i * 11 % 256) as u8).collect();
        let cw = rs.encode(&data).unwrap();
        let mut damaged = cw.clone();
        for p in [0usize, 3, 9, 17, 28, 33] {
            damaged[p] ^= 0x5A;
        }
        let mut work = damaged.clone();
        match rs.decode(&mut work) {
            Ok(rep) => {
                // If it claims success it must have produced the original codeword.
                assert_eq!(work, cw, "decoder claimed {} corrections but wrong output", rep.corrected_errors);
            }
            Err(e) => assert_eq!(e.code, ErrorCode::EccUncorrectable),
        }
    }

    #[test]
    fn block_layout_roundtrip_and_correction() {
        let data: Vec<u8> = (0..304u32).map(|i| (i * 13 % 256) as u8).collect();
        let mut cw = encode_blocks(&data, 2, 28).unwrap();
        assert_eq!(cw.len(), 304 + 56);
        let mut damaged = cw.clone();
        for p in [5usize, 77, 150, 200, 290, 330] {
            damaged[p] ^= 0xFF;
        }
        let corrected = decode_blocks(&mut damaged, 2, 28).unwrap();
        assert_eq!(corrected, 6);
        assert_eq!(&damaged[..304], &data[..]);
        let _ = &mut cw;
    }

    #[test]
    fn invalid_parameters_rejected() {
        assert_eq!(ReedSolomon::new(0).unwrap_err().code, ErrorCode::EccInvalidParameters);
        assert_eq!(ReedSolomon::new(7).unwrap_err().code, ErrorCode::EccInvalidParameters);
        assert_eq!(ReedSolomon::new(300).unwrap_err().code, ErrorCode::EccInvalidParameters);
        let rs = ReedSolomon::new(8).unwrap();
        let too_long = vec![0u8; 250];
        assert_eq!(rs.encode(&too_long).unwrap_err().code, ErrorCode::EccInvalidParameters);
    }
}
