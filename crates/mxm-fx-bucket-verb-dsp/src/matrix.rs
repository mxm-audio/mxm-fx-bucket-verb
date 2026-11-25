//! The 2×2 matrix that joins the two lines: **Couple** turns it, **Sign** says whether one return is
//! inverted.
//!
//! The lossless prototype of a feedback delay network is `G = U · diag(k_i)` with `U` unitary, stable
//! for every `k_i < 1` (Stautner & Puckette, *Designing Multi-Channel Reverberators*, CMJ 6(1), 1982,
//! eq. 8; `research:effects/feedback-delay-network-reverb.md` §3.1). Here `U` is a rotation, so it is
//! orthogonal **at every Couple**, and the per-line decay gains (`crate::room`) are the `k_i`. A blend
//! from the identity to a Hadamard (Abel and Huang's "diffusion", the same page §3.2) is not
//! orthogonal between its ends, which is why it is not used: the Decay law would move with Couple.

use std::f64::consts::FRAC_PI_4;

/// Whether one of the cross returns is inverted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// The rotation: orthogonal, so every echo keeps exactly its energy, coincident or not.
    Minus,
    /// The same couplings with no inverted return, scaled to norm one so it stays stable. Not
    /// orthogonal: a coinciding pair keeps all its energy while a lone echo loses some, so the regular
    /// pattern outlives the rest and the tail rings. Offered as that sound.
    Plus,
}

/// `[[to A from A, to A from B], [to B from A, to B from B]]` for `couple` in `0..=1`.
///
/// At zero both signs are the identity: two separate lines. At one, Minus is
/// `(1/√2)·[[1, 1], [−1, 1]]`, the joined room with one inverted return.
#[inline]
pub fn matrix(couple: f64, sign: Sign) -> [[f64; 2]; 2] {
    let theta = couple.clamp(0.0, 1.0) * FRAC_PI_4;
    let (s, c) = theta.sin_cos();
    match sign {
        Sign::Minus => [[c, s], [-s, c]],
        Sign::Plus => {
            // Symmetric, eigenvalues c + s and c − s: dividing by c + s puts the larger at one.
            let k = 1.0 / (c + s);
            [[k * c, k * s], [k * s, k * c]]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minus_is_orthogonal_at_every_couple() {
        for i in 0..=100 {
            let m = matrix(i as f64 / 100.0, Sign::Minus);
            // MᵀM = I.
            let a = m[0][0] * m[0][0] + m[1][0] * m[1][0];
            let b = m[0][1] * m[0][1] + m[1][1] * m[1][1];
            let ab = m[0][0] * m[0][1] + m[1][0] * m[1][1];
            assert!(
                (a - 1.0).abs() < 1e-12 && (b - 1.0).abs() < 1e-12 && ab.abs() < 1e-12,
                "{m:?}"
            );
        }
    }

    #[test]
    fn plus_has_norm_one_and_couple_zero_is_the_identity() {
        for i in 0..=100 {
            let m = matrix(i as f64 / 100.0, Sign::Plus);
            // Symmetric with non-negative entries: its norm is its larger eigenvalue, the row sum.
            assert!((m[0][0] + m[0][1] - 1.0).abs() < 1e-12, "{m:?}");
        }
        for sign in [Sign::Minus, Sign::Plus] {
            assert_eq!(matrix(0.0, sign), [[1.0, 0.0], [0.0, 1.0]]);
        }
    }

    #[test]
    fn couple_one_minus_is_the_joined_room_with_one_inverted_return() {
        let m = matrix(1.0, Sign::Minus);
        let h = std::f64::consts::FRAC_1_SQRT_2;
        let want = [[h, h], [-h, h]];
        for r in 0..2 {
            for c in 0..2 {
                assert!((m[r][c] - want[r][c]).abs() < 1e-12);
            }
        }
    }
}
