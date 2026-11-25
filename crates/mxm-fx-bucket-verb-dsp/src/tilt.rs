//! **Tone**: a tilt at the input, applied once before the lines and never inside the loop.
//!
//! A fixed tone filter in a feedback loop is no decay filter: it kills a network's sustain
//! (`research:effects/feedback-delay-network-reverb.md` §12, item 8, as mxm-shimmer measured). Set
//! once at the input, it colours the room as a whole; the chips' own filters darken each lap.
//!
//! Complementary one-poles: the high-pass is taken as `x − LP(x)`, so the centre is the input, to
//! rounding. Below the centre the high-pass fades out until the low-pass is alone; above it the
//! low-pass fades out until the high-pass is alone.

use mxm_dsp::guard::flush;
use std::f64::consts::TAU;

/// Where the two halves cross. **Chosen by ear** (the owner, 2026-11-25, "800 Hz", against 400 and
/// 1600 Hz rendered by `examples/bucket_verb_tilt_pivots.rs`).
pub const TILT_PIVOT_HZ: f64 = 800.0;

#[derive(Debug, Clone)]
pub struct Tilt {
    a: f64,
    lp: f64,
}

impl Tilt {
    pub fn new(sample_rate: f32) -> Self {
        Self::with_pivot(sample_rate, TILT_PIVOT_HZ)
    }

    /// A tilt about another pivot: for choosing `TILT_PIVOT_HZ` by ear
    /// (`examples/bucket_verb_tilt_pivots.rs`).
    pub fn with_pivot(sample_rate: f32, pivot_hz: f64) -> Self {
        Self {
            a: 1.0 - (-TAU * pivot_hz / sample_rate as f64).exp(),
            lp: 0.0,
        }
    }

    /// `tone` in `−1..=1`: −1 the low-pass alone, 0 the input, +1 the high-pass alone.
    #[inline]
    pub fn process(&mut self, x: f32, tone: f32) -> f32 {
        let x = x as f64;
        self.lp += self.a * (x - self.lp);
        self.lp = flush(self.lp as f32) as f64;
        let hp = x - self.lp;
        let t = tone.clamp(-1.0, 1.0) as f64;
        let y = if t <= 0.0 {
            self.lp + (1.0 + t) * hp
        } else {
            (1.0 - t) * self.lp + hp
        };
        y as f32
    }

    pub fn reset(&mut self) {
        self.lp = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_centre_is_the_input() {
        let mut t = Tilt::new(48_000.0);
        let mut seed = 1u32;
        for _ in 0..10_000 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let x = (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0;
            let y = t.process(x, 0.0);
            assert!((y - x).abs() < 1e-6, "{x} → {y}");
        }
    }

    #[test]
    fn the_ends_are_a_low_pass_and_a_high_pass() {
        let rms = |tone: f32, hz: f64| {
            let mut t = Tilt::new(48_000.0);
            let mut acc = 0.0f64;
            for n in 0..48_000 {
                let x = (TAU * hz * n as f64 / 48_000.0).sin() as f32;
                let y = t.process(x, tone);
                if n >= 24_000 {
                    acc += (y as f64) * (y as f64);
                }
            }
            (acc / 24_000.0).sqrt()
        };
        // Dark end: lows pass, highs fall; bright end the reverse.
        assert!(rms(-1.0, 100.0) > 0.65 && rms(-1.0, 8_000.0) < 0.1);
        assert!(rms(1.0, 8_000.0) > 0.65 && rms(1.0, 100.0) < 0.1);
    }
}
