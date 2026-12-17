//! Projective transform (homography) used for perspective correction.
//!
//! The 8 degrees of freedom are solved from four point correspondences with
//! Gaussian elimination. This is standard projective geometry, applied to the
//! NAYR frame corners detected by the vision engine.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Homography {
    pub m: [f64; 9],
}

impl Homography {
    pub fn identity() -> Self {
        Homography { m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] }
    }

    pub fn apply(&self, x: f64, y: f64) -> (f64, f64) {
        let m = &self.m;
        let w = m[6] * x + m[7] * y + m[8];
        if w.abs() < 1e-12 {
            return (f64::NAN, f64::NAN);
        }
        ((m[0] * x + m[1] * y + m[2]) / w, (m[3] * x + m[4] * y + m[5]) / w)
    }

    /// Solve the transform mapping `src` to `dst` (both in order TL, TR, BR, BL).
    pub fn from_quads(src: &[(f64, f64); 4], dst: &[(f64, f64); 4]) -> Option<Homography> {
        let mut a = [[0.0f64; 9]; 8];
        for i in 0..4 {
            let (x, y) = src[i];
            let (u, v) = dst[i];
            a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
            a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
        }
        // Gaussian elimination with partial pivoting on the 8x9 augmented system.
        for col in 0..8 {
            let mut pivot = col;
            for row in col + 1..8 {
                if a[row][col].abs() > a[pivot][col].abs() {
                    pivot = row;
                }
            }
            if a[pivot][col].abs() < 1e-12 {
                return None;
            }
            a.swap(col, pivot);
            let d = a[col][col];
            for j in col..9 {
                a[col][j] /= d;
            }
            for row in 0..8 {
                if row != col {
                    let f = a[row][col];
                    if f != 0.0 {
                        for j in col..9 {
                            a[row][j] -= f * a[col][j];
                        }
                    }
                }
            }
        }
        Some(Homography {
            m: [a[0][8], a[1][8], a[2][8], a[3][8], a[4][8], a[5][8], a[6][8], a[7][8], 1.0],
        })
    }

    /// Exact inverse by adjugate (a projective transform is always invertible
    /// when it maps a non-degenerate quad).
    pub fn invert(&self) -> Option<Homography> {
        let m = &self.m;
        let det = m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
            + m[2] * (m[3] * m[7] - m[4] * m[6]);
        if det.abs() < 1e-14 {
            return None;
        }
        let inv = 1.0 / det;
        Some(Homography {
            m: [
                (m[4] * m[8] - m[5] * m[7]) * inv,
                (m[2] * m[7] - m[1] * m[8]) * inv,
                (m[1] * m[5] - m[2] * m[4]) * inv,
                (m[5] * m[6] - m[3] * m[8]) * inv,
                (m[0] * m[8] - m[2] * m[6]) * inv,
                (m[2] * m[3] - m[0] * m[5]) * inv,
                (m[3] * m[7] - m[4] * m[6]) * inv,
                (m[1] * m[6] - m[0] * m[7]) * inv,
                (m[0] * m[4] - m[1] * m[3]) * inv,
            ],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_corners_exactly() {
        let src = [(0.0, 0.0), (100.0, 0.0), (100.0, 80.0), (0.0, 80.0)];
        let dst = [(10.0, 12.0), (140.0, 5.0), (150.0, 90.0), (5.0, 100.0)];
        let h = Homography::from_quads(&src, &dst).unwrap();
        for i in 0..4 {
            let (x, y) = h.apply(src[i].0, src[i].1);
            assert!((x - dst[i].0).abs() < 1e-6, "x {} vs {}", x, dst[i].0);
            assert!((y - dst[i].1).abs() < 1e-6, "y {} vs {}", y, dst[i].1);
        }
    }

    #[test]
    fn inverse_roundtrip() {
        let src = [(0.0, 0.0), (200.0, 0.0), (200.0, 200.0), (0.0, 200.0)];
        let dst = [(30.0, 20.0), (180.0, 40.0), (170.0, 190.0), (20.0, 160.0)];
        let h = Homography::from_quads(&src, &dst).unwrap();
        let inv = h.invert().unwrap();
        for (x, y) in [(0.0, 0.0), (50.0, 50.0), (199.0, 3.0), (12.5, 178.0)] {
            let (u, v) = h.apply(x, y);
            let (bx, by) = inv.apply(u, v);
            assert!((bx - x).abs() < 1e-6 && (by - y).abs() < 1e-6);
        }
    }

    #[test]
    fn degenerate_quad_rejected() {
        let src = [(0.0, 0.0), (10.0, 0.0), (20.0, 0.0), (30.0, 0.0)];
        let dst = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        assert!(Homography::from_quads(&src, &dst).is_none());
    }
}
