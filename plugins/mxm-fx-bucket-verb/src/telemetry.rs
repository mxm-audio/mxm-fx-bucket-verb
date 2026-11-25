//! The **only** channel from the audio thread to the editor, as mxm-bucket-delay's.
//!
//! Atomics, written once per block, read whenever the editor happens to look. No locks, no
//! allocation, and the UI may drop as many frames as it likes: a display that made the audio
//! thread wait would be a display that could cause a dropout.
//!
//! **The meter is `mxm_telemetry`'s**, held as `meter`, with one policy for every plugin: a peak
//! is max-combined and reset when the UI reads it, a clip latches until acknowledged (design
//! system §5.4), and a non-finite peak latches the clip and is never the level.
//!
//! # The ring is what the room display is lit by
//!
//! The brief's §8: the lines' paths brighten with **the wet the audio thread added**, the output
//! against the dry the crossfade left, so a room that has parked goes dark (`editor::display`).
//!
//! # The tempo
//!
//! Size and Rate select a division while their syncs follow the host, and the panel has to name it.
//! A tempo reaches a plugin only inside `process`, so it comes through here.
//!
//! # The taps' levels in force
//!
//! The brief's §8 and §12: each mark's brightness and height is its tap's level in force, its fader
//! and the tap motion together, which only the audio thread knows. Written once a block from the
//! room (`Room::tap_levels`); **while the room is quiet there are none**, and the display draws the
//! faders, which is what each tap starts from. A host that stops calling a quiet plugin leaves it
//! so, because its last block was a quiet one: a fader moved meanwhile is drawn where it is.
//!
//! # The host's rate
//!
//! The room holds its faster line under a multiple of the host's rate, so the delays in force at a
//! small Size depend on it, and the display draws the delays in force
//! (`mxm_fx_bucket_verb_dsp::delays_in_force`). Written at activation; until one,
//! [`crate::DEFAULT_SAMPLE_RATE`], the rate the plugin builds its room at. A geometry, never a size:
//! the display's own size is a constant beside its drawing.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use mxm_fx_bucket_verb_dsp::TAPS;

#[derive(Debug)]
pub struct Telemetry {
    /// The output level and its clip latch: the collection's one meter policy
    /// (`mxm_telemetry::PeakMeter`).
    pub meter: mxm_telemetry::PeakMeter,
    /// The loudest wet the block added, max-combined, reset on read.
    ring: AtomicU32,
    /// The host's tempo, or none. **Not a meter**: overwritten each block and never cleared on
    /// read, because the editor wants the tempo in force.
    tempo: mxm_tempo::TempoCell,
    /// The rate the room runs at, in hertz, as `f32` bits: overwritten at activation, never cleared.
    sample_rate: AtomicU32,
    /// Each tap's level in force, A's six then B's, as `f32` bits, and whether there are any: not a
    /// meter, overwritten each block and never cleared on read.
    levels: [[AtomicU32; TAPS]; 2],
    levels_live: AtomicBool,
}

impl Default for Telemetry {
    fn default() -> Self {
        Self::new()
    }
}

impl Telemetry {
    pub fn new() -> Self {
        Self {
            meter: mxm_telemetry::PeakMeter::new(),
            ring: AtomicU32::new(0),
            tempo: mxm_tempo::TempoCell::new(),
            sample_rate: AtomicU32::new(crate::DEFAULT_SAMPLE_RATE.to_bits()),
            levels: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU32::new(0))),
            levels_live: AtomicBool::new(false),
        }
    }

    pub fn shared() -> Arc<Self> {
        Arc::new(Self::new())
    }

    /// Max-combines `ring` into what the editor has not read yet. A non-finite value is not a level.
    pub fn publish_ring(&self, ring: f32) {
        if !ring.is_finite() {
            return;
        }
        let ring = ring.abs();
        let mut current = self.ring.load(Ordering::Relaxed);
        while f32::from_bits(current) < ring {
            match self.ring.compare_exchange_weak(
                current,
                ring.to_bits(),
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return,
                Err(seen) => current = seen,
            }
        }
    }

    /// The loudest wet since the last read, and the slot cleared.
    pub fn take_ring(&self) -> f32 {
        f32::from_bits(self.ring.swap(0, Ordering::Relaxed))
    }

    /// The host's tempo this block, or `None` where it gave none.
    pub fn publish_tempo(&self, bpm: Option<f64>) {
        self.tempo.publish(bpm);
    }

    /// The tempo the audio thread last saw. `None` until a block has run, and in a host with no
    /// transport.
    pub fn tempo(&self) -> Option<f64> {
        self.tempo.get()
    }

    /// The rate the room was activated at. A rate that is not a positive number is not one.
    pub fn publish_sample_rate(&self, hz: f32) {
        if hz.is_finite() && hz > 0.0 {
            self.sample_rate.store(hz.to_bits(), Ordering::Relaxed);
        }
    }

    /// The rate the room runs at: the last activation's, or [`crate::DEFAULT_SAMPLE_RATE`] before
    /// one.
    pub fn sample_rate(&self) -> f32 {
        f32::from_bits(self.sample_rate.load(Ordering::Relaxed))
    }

    /// The taps' levels in force this block, or `None` while the room is quiet. A level that is not
    /// finite is no level: it is drawn as nothing.
    pub fn publish_levels(&self, levels: Option<[[f32; TAPS]; 2]>) {
        if let Some(levels) = levels {
            for (cells, line) in self.levels.iter().zip(levels) {
                for (cell, level) in cells.iter().zip(line) {
                    let level = if level.is_finite() {
                        level.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    cell.store(level.to_bits(), Ordering::Relaxed);
                }
            }
        }
        self.levels_live.store(levels.is_some(), Ordering::Relaxed);
    }

    /// The taps' levels the audio thread last put in force, or `None` before one has and while the
    /// room is quiet, when each tap stands at its fader.
    pub fn tap_levels(&self) -> Option<[[f32; TAPS]; 2]> {
        self.levels_live.load(Ordering::Relaxed).then(|| {
            std::array::from_fn(|line| {
                std::array::from_fn(|t| {
                    f32::from_bits(self.levels[line][t].load(Ordering::Relaxed))
                })
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_is_its_own_channel_and_is_cleared_on_read() {
        let t = Telemetry::new();
        t.publish_ring(0.25);
        t.publish_ring(0.5);
        t.publish_ring(0.1);
        t.publish_ring(f32::NAN);
        t.meter.publish(0.9);
        assert_eq!(t.take_ring(), 0.5);
        assert_eq!(t.take_ring(), 0.0);
        assert_eq!(t.meter.take(), 0.9);
    }

    #[test]
    fn the_rate_is_the_activations_and_the_default_before_one() {
        let t = Telemetry::new();
        assert_eq!(t.sample_rate(), crate::DEFAULT_SAMPLE_RATE);
        t.publish_sample_rate(96_000.0);
        t.publish_sample_rate(f32::NAN);
        t.publish_sample_rate(0.0);
        assert_eq!(t.sample_rate(), 96_000.0, "reading it must not clear it");
    }

    /// **The levels are the ones in force**, not a meter: none before a block and while the room is
    /// quiet, held to nought to one, and not cleared by reading them.
    #[test]
    fn the_levels_are_the_ones_in_force() {
        let t = Telemetry::new();
        assert_eq!(t.tap_levels(), None, "no block has run yet");
        let mut levels = [[0.25; TAPS]; 2];
        levels[1][5] = 3.0;
        levels[0][2] = f32::NAN;
        t.publish_levels(Some(levels));
        let read = t.tap_levels().expect("a running room's levels");
        assert_eq!(
            read,
            t.tap_levels().unwrap(),
            "reading them must not clear them"
        );
        assert_eq!(read[0][0], 0.25);
        assert_eq!(read[1][5], 1.0);
        assert_eq!(read[0][2], 0.0);
        t.publish_levels(None);
        assert_eq!(t.tap_levels(), None, "a quiet room has none");
    }

    #[test]
    fn the_tempo_is_the_one_in_force_rather_than_a_meter() {
        let t = Telemetry::new();
        assert_eq!(t.tempo(), None, "no block has run yet");
        t.publish_tempo(Some(120.0));
        t.publish_tempo(Some(90.0));
        assert_eq!(t.tempo(), Some(90.0));
        assert_eq!(t.tempo(), Some(90.0), "reading it must not clear it");
        t.publish_tempo(None);
        assert_eq!(t.tempo(), None);
    }
}
