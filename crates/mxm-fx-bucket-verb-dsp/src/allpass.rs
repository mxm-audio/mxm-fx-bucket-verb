//! **A chip allpass** (P9a of ops' `plans/plan-mxm-fx-bucket-verb.md`; the brief, §13): Schroeder's
//! allpass whose delay is one of the delay's chips, as it is.
//!
//! Schroeder, *Natural sounding artificial reverberation*, JAES 10(3), 1962: with `D` a delay,
//!
//! ```text
//! v = x + g·D(v)
//! y = −g·v + D(v)
//! ```
//!
//! passes every frequency at unity and smears an impulse into a train of echoes `D` apart, each `g`
//! times the last. Dattorro (*Effect Design, Part 1*, JAES 45(9), 1997) uses four in series before his
//! tank and one inside each half of it, the latter with its sign turned (his "decay diffusion").
//!
//! **Here `D` is a `Bbd`**, mxm-bucket-delay's MN3007 model with its filters, its noise, its curve and
//! its clock, read at its last tap and AC-coupled as every circuit around the chip is. So it is not
//! an ideal delay: its filters roll off above a third of its clock, its curve's slope passes one,
//! it adds its floor and it resamples at its clock. **Its stability is therefore measured, not
//! assumed** (`examples/bucket_verb_allpass_gate.rs`): the gains this crate uses are the ones that
//! gate found never to gain.
//!
//! `D` reads the chip's output one host sample on: the recursion has to, and the feedforward reads
//! the same value, so the two paths share one delay and the form stays an allpass of `D·z⁻¹`.

use mxm_bucket_delay_dsp::bbd::{FilterMode, STAGES_PER_CLOCK_PERIOD, TAPS};
use mxm_bucket_delay_dsp::{Bbd, CLOCK_MAX_HZ, CLOCK_MIN_HZ, Clock, Line};
use mxm_dsp::guard::{finite_or, flush};

use crate::room::{Coupling, HOST_CLOCK_MULTIPLE};

/// Every diffuser is the delay's shortest part, the MN3007 (the brief, §13): the shortest delays
/// at the clocks the host allows.
pub const DIFFUSER_CHIP: Line = Line::S1024;

/// The bank a diffuser's chip is handed: its last tap alone, so `D` is the chip's whole length.
const LAST_TAP: [f32; TAPS] = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// The clock that puts the diffuser's chip at `delay_s`, held where the room holds its lines: inside
/// the driver's range and under `HOST_CLOCK_MULTIPLE` × the host's rate (P1: past it, what folds
/// back regenerates). A delay shorter than that allows is the shortest it allows.
pub fn diffuser_clock_hz(delay_s: f64, sample_rate: f32) -> f64 {
    diffuser_clock_under(delay_s, sample_rate, HOST_CLOCK_MULTIPLE)
}

/// [`diffuser_clock_hz`], held under `multiple` × the host's rate instead: a loop allpass's ceiling
/// (`room::LOOP_CLOCK_MULTIPLE`).
pub fn diffuser_clock_under(delay_s: f64, sample_rate: f32, multiple: f64) -> f64 {
    let hi = CLOCK_MAX_HZ.min(multiple * sample_rate as f64);
    let hz = DIFFUSER_CHIP.stages() as f64 / (STAGES_PER_CLOCK_PERIOD as f64 * delay_s.max(1e-6));
    hz.clamp(CLOCK_MIN_HZ, hi.max(CLOCK_MIN_HZ))
}

/// One chip allpass: the chip, its coupling and the delayed value both paths read.
#[derive(Debug, Clone)]
pub struct ChipAllpass {
    chip: Bbd,
    coupling: Coupling,
    /// `D(v)`: the chip's coupled output, one host sample on.
    d: f32,
}

impl ChipAllpass {
    /// Allocates (the chip's buffer); call at activation.
    pub fn new(seed: u32, filter: FilterMode, sample_rate: f32) -> Self {
        let mut chip = Bbd::new(DIFFUSER_CHIP, seed);
        chip.set_filter_mode(filter);
        chip.set_tap_gains(LAST_TAP);
        Self {
            chip,
            coupling: Coupling::new(sample_rate),
            d: 0.0,
        }
    }

    /// The chips' filters, the room's own Filter: every chip in it is fitted alike.
    pub fn set_filter_mode(&mut self, filter: FilterMode) {
        self.chip.set_filter_mode(filter);
    }

    /// The chips' bias trimmer, the room's own Bias.
    #[inline]
    pub fn set_bias(&mut self, bias: f32) {
        self.chip.set_bias(bias);
    }

    /// Empty the chip and everything after it.
    pub fn clear(&mut self) {
        self.chip.clear();
        self.coupling.reset();
        self.d = 0.0;
    }

    /// One host sample through the allpass at gain `g` (signed: Dattorro's tank turns it), its chip
    /// clocked at `clock`, `dt` the host's period.
    #[inline]
    pub fn process(&mut self, x: f32, g: f32, clock: Clock, dt: f64) -> f32 {
        let d = self.d;
        let v = finite_or(x + g * d, 0.0);
        let y = flush(-g * v + d);
        let (out, _) = self.chip.process(v, clock, dt, false);
        self.d = self.coupling.process(out);
        y
    }

    /// The chip itself, for tests and examples (its noiseless twin, `Bbd::silence_noise`, under the
    /// delay's `test-hooks`). Not for the plugin.
    #[doc(hidden)]
    pub fn chip_mut(&mut self) -> &mut Bbd {
        &mut self.chip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    /// A 1 ms Hann pulse, its peak 0.25: inside every diffuser's passband, so a chip's filters
    /// neither spread nor lower it (a one-sample click would lose its top to them).
    const PULSE: usize = 48;

    fn pulse(i: usize) -> f32 {
        if i < PULSE {
            0.25 * (std::f32::consts::PI * (i as f32 + 0.5) / PULSE as f32)
                .sin()
                .powi(2)
        } else {
            0.0
        }
    }

    fn pulse_response(g: f32, delay_s: f64, n: usize) -> Vec<f32> {
        let mut ap = ChipAllpass::new(1, FilterMode::Tracking, FS);
        ap.chip_mut().silence_noise();
        let clock = Clock::from_hz(diffuser_clock_hz(delay_s, FS));
        (0..n)
            .map(|i| ap.process(pulse(i), g, clock, 1.0 / FS as f64))
            .collect()
    }

    fn energy(x: &[f32]) -> f32 {
        x.iter().map(|v| v * v).sum()
    }

    /// **At zero gain it is the chip's delay**: the pulse comes back once, at the chip's length for
    /// its clock (`N / 2f`) within its filters' group delay (under six clock periods), and nothing
    /// passes directly.
    #[test]
    fn its_delay_at_zero_gain_is_the_chips() {
        for delay_s in [0.0036, 0.0048, 0.0093, 0.0127, 0.040] {
            let h = pulse_response(0.0, delay_s, 4_800);
            assert!(
                h[..PULSE].iter().all(|v| *v == 0.0),
                "{delay_s}: a direct path"
            );
            let peak = h
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .unwrap()
                .0;
            let late_s = (peak as f64 - (PULSE as f64 - 1.0) / 2.0) / FS as f64 - delay_s;
            let filters_s = 6.0 / diffuser_clock_hz(delay_s, FS);
            assert!(
                (-1.0 / FS as f64..filters_s).contains(&late_s),
                "{delay_s} s: {} ms late",
                late_s * 1e3
            );
        }
    }

    /// **Its echoes are `D` apart, each `g` times the last**, and the first is `1 − g²` of the
    /// pulse: Schroeder's train, through the chip.
    #[test]
    fn its_echoes_are_the_trains() {
        for g in [0.6f32, -0.6] {
            let delay_s = 0.0127;
            let h = pulse_response(g, delay_s, 9_600);
            let direct = h[..PULSE].iter().fold(0f32, |m, v| m.max(v.abs()));
            let top = (0..PULSE).map(pulse).fold(0f32, f32::max);
            assert!(
                (direct - g.abs() * top).abs() < 1e-6,
                "the direct path: {direct}"
            );
            let d = (delay_s * FS as f64).round() as usize;
            let window = |k: usize| energy(&h[k * d - PULSE / 2..k * d + 2 * PULSE]).sqrt();
            let first = window(1) / energy(&h[..PULSE]).sqrt() * g.abs();
            assert!(
                (first - (1.0 - g * g)).abs() < 0.03,
                "{g}: first echo {first}"
            );
            for k in 2..5 {
                let ratio = window(k) / window(k - 1);
                assert!(
                    (ratio - g.abs()).abs() < 0.03,
                    "{g}: echo {k} over {}: {ratio}",
                    k - 1
                );
            }
        }
    }

    /// **Its energy is the input's**, in the band its chip passes: an allpass.
    #[test]
    fn its_energy_is_the_inputs() {
        for g in [0.75f32, -0.7] {
            let h = pulse_response(g, 0.0093, 48_000);
            let ratio = energy(&h) / (0..PULSE).map(|i| pulse(i) * pulse(i)).sum::<f32>();
            assert!((ratio - 1.0).abs() < 0.02, "{g}: energy ratio {ratio}");
        }
    }

    /// **The clock is held where the room holds its lines**: under 3.5 × the host's rate, so the
    /// shortest delay a diffuser reaches at 48 kHz is about 3 ms.
    #[test]
    fn the_clock_is_held_under_the_hosts_multiple() {
        let hz = diffuser_clock_hz(0.001, FS);
        assert!((hz - HOST_CLOCK_MULTIPLE * FS as f64).abs() < 1e-6, "{hz}");
        let hz = diffuser_clock_hz(10.0, FS);
        assert_eq!(hz, CLOCK_MIN_HZ);
    }
}
