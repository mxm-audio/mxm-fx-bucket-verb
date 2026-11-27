//! Each modulation target's **travel**: how its knob's position, nought to one, maps to its value.
//!
//! **Declared once, here** (the brief, §12). The plugin's parameters take their ranges from these
//! (`params.rs`), and the room moves a modulated target along the same travel
//! (`Room::control`), so a route's amount is a fraction of the knob's whole travel in its own curve
//! and the two cannot disagree. The arithmetic is nice-plug's `FloatRange::Linear` and `Skewed`, in
//! `f32` as nice-plug does it, because a preset stores the normalised position and a range a rounding
//! away from the parameter's would move every stored value; the plugin's
//! `the_travels_are_the_parameters_ranges` holds the two to the bit.
//!
//! # Log travels
//!
//! The brief's "log" curves (Size, Ratio, Decay, Rate) are a power skew with the range's geometric
//! mean at the middle of the travel ([`Travel::log`]): nice-plug has no logarithmic range, and this
//! skew meets a log law at both ends and the middle (Decay's 2 s, Ratio's unity), a few percent of
//! the travel from one between them.

use crate::routing::{TARGETS, target};

/// Size's range, seconds: line A's last tap's delay (the brief, §5).
pub const MIN_SIZE_S: f32 = 0.005;
/// See [`MIN_SIZE_S`].
pub const MAX_SIZE_S: f32 = 0.25;
/// Ratio's range, B's clock over A's (the brief, §5).
pub const MIN_RATIO: f32 = 0.25;
/// See [`MIN_RATIO`].
pub const MAX_RATIO: f32 = 4.0;
/// Decay's range, T60 in seconds (the brief, §5).
pub const MIN_DECAY_S: f32 = 0.2;
/// See [`MIN_DECAY_S`].
pub const MAX_DECAY_S: f32 = 20.0;
/// Drive's range in decibels (the brief, §5): a linear gain whose decibels spread evenly.
pub const DRIVE_DB: (f32, f32) = (-12.0, 18.0);
/// Wobble's Rate in hertz (the brief, §5).
pub const RATE_HZ: (f32, f32) = (0.05, 8.0);

/// A knob's travel: nice-plug's `FloatRange::Linear` and `FloatRange::Skewed`, in the DSP's terms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Travel {
    /// Even from `min` to `max`.
    Linear { min: f32, max: f32 },
    /// `min + (max − min) · n^(1/factor)`: a power skew.
    Skewed { min: f32, max: f32, factor: f32 },
}

/// nice-plug's `util::db_to_gain`, to the bit: `10^(dB / 20)`, nothing at −100 dB and under.
#[must_use]
pub fn db_to_gain(db: f32) -> f32 {
    if db > -100.0 {
        10.0f32.powf(db * 0.05)
    } else {
        0.0
    }
}

impl Travel {
    /// Even from `min` to `max`.
    #[must_use]
    pub const fn linear(min: f32, max: f32) -> Self {
        Self::Linear { min, max }
    }

    /// The power skew that puts the range's geometric mean at the middle of the travel.
    #[must_use]
    pub fn log(min: f32, max: f32) -> Self {
        let centre = (min * max).sqrt();
        Self::Skewed {
            min,
            max,
            factor: 0.5f32.ln() / ((centre - min) / (max - min)).ln(),
        }
    }

    /// A linear gain from `db.0` to `db.1` whose decibels spread evenly: nice-plug's
    /// `FloatRange::gain_skew_factor`, its middle decibel at the middle of the travel.
    #[must_use]
    pub fn gain(db: (f32, f32)) -> Self {
        let (min, max) = (db_to_gain(db.0), db_to_gain(db.1));
        let middle = db_to_gain((db.1 + db.0) / 2.0);
        Self::Skewed {
            min,
            max,
            factor: 0.5f32.log((middle - min) / (max - min)),
        }
    }

    /// Its lowest and highest values.
    #[must_use]
    pub const fn bounds(self) -> (f32, f32) {
        match self {
            Self::Linear { min, max } | Self::Skewed { min, max, .. } => (min, max),
        }
    }

    /// Where on the travel, nought to one, `plain` sits, held to it.
    #[inline]
    #[must_use]
    pub fn normalize(self, plain: f32) -> f32 {
        match self {
            Self::Linear { min, max } => (plain.clamp(min, max) - min) / (max - min),
            Self::Skewed { min, max, factor } => {
                ((plain.clamp(min, max) - min) / (max - min)).powf(factor)
            }
        }
    }

    /// The value at `normalized` of the travel, held to nought to one.
    #[inline]
    #[must_use]
    pub fn unnormalize(self, normalized: f32) -> f32 {
        let normalized = normalized.clamp(0.0, 1.0);
        match self {
            Self::Linear { min, max } => (normalized * (max - min)) + min,
            Self::Skewed { min, max, factor } => {
                (normalized.powf(factor.recip()) * (max - min)) + min
            }
        }
    }

    /// **`plain` moved `offset` of the whole travel, in its own curve, and held to the travel**:
    /// what a route does to its target.
    #[inline]
    #[must_use]
    pub fn moved(self, plain: f32, offset: f32) -> f32 {
        self.unnormalize(self.normalize(plain) + offset)
    }
}

/// Target `target`'s travel (`routing::target`), the one its parameter's range is built from.
#[must_use]
pub fn of(target: usize) -> Travel {
    match target {
        target::SIZE => Travel::log(MIN_SIZE_S, MAX_SIZE_S),
        target::RATIO => Travel::log(MIN_RATIO, MAX_RATIO),
        target::DECAY => Travel::log(MIN_DECAY_S, MAX_DECAY_S),
        target::BIAS | target::TONE => Travel::linear(-1.0, 1.0),
        target::DRIVE => Travel::gain(DRIVE_DB),
        target::RATE => Travel::log(RATE_HZ.0, RATE_HZ.1),
        // Couple, Diffusion, Density, Wobble and Mix: nought to one.
        _ => Travel::linear(0.0, 1.0),
    }
}

/// Every target's travel, in target order.
#[must_use]
pub fn all() -> [Travel; TARGETS] {
    core::array::from_fn(of)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each travel runs from its range's bottom to its top, keeps order, and comes back where it
    /// started within `f32` rounding.
    #[test]
    fn every_travel_runs_end_to_end_and_round_trips() {
        for (t, travel) in all().into_iter().enumerate() {
            let (min, max) = travel.bounds();
            assert_eq!(travel.unnormalize(0.0), min, "target {t}");
            assert!((travel.unnormalize(1.0) - max).abs() <= 1e-6 * max.abs().max(1.0));
            let mut last = f32::MIN;
            for step in 0..=100 {
                let n = step as f32 / 100.0;
                let v = travel.unnormalize(n);
                assert!(v >= last, "target {t} at {n}");
                last = v;
                assert!((travel.normalize(v) - n).abs() < 1e-4, "target {t} at {n}");
            }
        }
    }

    /// **The log travels put the geometric mean at the middle**: Decay's 2 s, Ratio's unity.
    #[test]
    fn the_log_travels_are_centred_on_the_geometric_mean() {
        assert!((of(target::DECAY).unnormalize(0.5) - 2.0).abs() < 1e-4);
        assert!((of(target::RATIO).unnormalize(0.5) - 1.0).abs() < 1e-4);
        // Drive's middle decibel, +3 dB, at its middle.
        let middle = of(target::DRIVE).unnormalize(0.5);
        assert!((20.0 * middle.log10() - 3.0).abs() < 1e-3, "{middle}");
    }

    /// **A move is held to the travel**: past either end it stops there.
    #[test]
    fn a_move_is_held_to_the_travel() {
        for travel in all() {
            let (min, max) = travel.bounds();
            let mid = travel.unnormalize(0.5);
            assert_eq!(travel.moved(mid, 5.0), travel.unnormalize(1.0));
            assert_eq!(travel.moved(mid, -5.0), min);
            assert!(travel.moved(max, 0.3) <= travel.unnormalize(1.0));
        }
    }
}
