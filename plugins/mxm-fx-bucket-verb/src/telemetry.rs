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
//! # The host's rate
//!
//! The room holds its faster line under a multiple of the host's rate, so the delays in force at a
//! small Size depend on it, and the display draws the delays in force
//! (`mxm_fx_bucket_verb_dsp::delays_in_force`). Written at activation; until one,
//! [`crate::DEFAULT_SAMPLE_RATE`], the rate the plugin builds its room at. A geometry, never a size:
//! the display's own size is a constant beside its drawing.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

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
