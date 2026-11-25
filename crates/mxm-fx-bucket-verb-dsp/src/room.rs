//! The room: two of the delay's lines, their taps, the clocks, the decay gains and the matrix.
//!
//! P1's core (ops' `plans/plan-mxm-fx-bucket-verb.md`): everything a render needs to be heard and
//! measured. The activity contract, the snap to exact zero, `Tail` and the structural fades are
//! P3's, so here a structural change clears the lines at once.

use mxm_bucket_delay_dsp::bbd::{
    BIAS_OFFSET, BIAS_THD_MULTIPLIER, FilterMode, STAGES_PER_CLOCK_PERIOD, TAPS, nonlinearity,
};
use mxm_bucket_delay_dsp::compander::{Compander, Expander};
use mxm_bucket_delay_dsp::{Bbd, CLOCK_MAX_HZ, CLOCK_MIN_HZ, Clock, Line, Return};
use mxm_dsp::guard::{finite_or, flush};
use std::f64::consts::{FRAC_PI_4, TAU};

use crate::matrix::{Sign, matrix};
use crate::tilt::Tilt;

/// The golden ratio, Ratio's default: the hardest number to approximate with a fraction, so the two
/// lines' echoes coincide as rarely as they can.
pub const PHI: f64 = 1.618_033_988_749_895;

/// The glide of the base clock and of Ratio, seconds. **Chosen**: moving Size bends the pitch of
/// what the lines hold, as the hardware does, and this is how fast it slides.
pub const GLIDE_S: f64 = 0.08;

/// How fast every other continuous control follows its target, seconds. **Chosen.**
pub const SMOOTH_S: f64 = 0.02;

/// The AC coupling at each line's output and takeoff, a one-pole high-pass. **Chosen**: every
/// circuit around the chip is AC-coupled, and it keeps the DC the nonlinearity's square term makes
/// from circulating.
pub const COUPLING_HZ: f64 = 5.0;

/// Wobble's full depth, cents of the base clock. **Chosen**, about a millisecond on a 50 ms line
/// (`research:effects/feedback-delay-network-reverb.md` §6); the brief settles it.
pub const WOBBLE_MAX_CENTS: f64 = 100.0;

/// The bank weight under which a line's faders blend toward the shape last held, so the bank the
/// `Bbd` is handed is continuous in the faders and never closes its mixer. **Chosen**, well above the
/// delay's own `TAP_WEIGHT_FLOOR`.
pub const BANK_FLOOR: f32 = 0.05;

/// The fastest a line is clocked, as a multiple of the host's rate. **Measured** by
/// `examples/bucket_verb_stability.rs` (`small-*`): at Decay 20 s the MN3011 decayed with its faster
/// line at 3.75× the host rate and rang on at 7×; 3.5 keeps a margin. A chip clocked past it adds only
/// bandwidth no host can carry, so it limits the smallest room on a long chip (about 16 ms on the
/// MN3011 at Ratio φ and 48 kHz), never what is heard.
pub const HOST_CLOCK_MULTIPLE: f64 = 3.5;

/// How far under the chip's steepest slope the loop gain is held. **Chosen**, small: the ceiling is
/// there to remove the curve's excess gain, not to shorten the room.
pub const CEILING_MARGIN: f64 = 0.003;

/// The chip's slope where it rests, and its steepest anywhere the input can drive it, at this chip's
/// drive and this bias (`mxm-bucket-delay-dsp`'s `Bbd::distort`). Raffel & Smith's curve
/// `f(u) = u − a·u² − b·u³ + a` has slope `1 − 2a·u − 3b·u²`, above one for negative u and steepest at
/// `u = −a/(3b) = −0.75`; the input is clamped to full scale, so u spans `offset ± drive`.
pub fn chip_slopes(chip: Line, bias: f32) -> (f64, f64) {
    let (a, b) = (nonlinearity::A as f64, nonlinearity::B as f64);
    let slope = |u: f64| 1.0 - 2.0 * a * u - 3.0 * b * u * u;
    let bias = bias.clamp(-1.0, 1.0) as f64;
    let drive =
        chip.distortion_drive() as f64 * (1.0 + (BIAS_THD_MULTIPLIER as f64 - 1.0) * bias.abs());
    let offset = BIAS_OFFSET as f64 * bias;
    let (lo, hi) = ((offset - drive).max(-1.0), (offset + drive).min(1.0));
    let steepest = slope((-a / (3.0 * b)).clamp(lo, hi));
    (slope(offset), steepest)
}

/// The structural settings: a change to them clears the lines (P3 fades it).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// Both lines fit this chip: the delay's three single parts.
    pub chip: Line,
    pub filter: FilterMode,
    pub noise: Noise,
}

/// How the chips' floor is handled: P1 hears both (the plan's *Noise, and doing nothing*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Noise {
    /// No compander: the floor stays put; the snap is timed.
    Plain,
    /// The delay's compander on each line: the floor falls with the signal.
    Compander,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            chip: Line::S3328,
            filter: FilterMode::Tracking,
            noise: Noise::Plain,
        }
    }
}

/// The continuous settings.
#[derive(Debug, Clone, Copy)]
pub struct Controls {
    /// Line A's last tap's delay, seconds: Size, which sets the base clock.
    pub size_s: f64,
    /// B's clock over A's.
    pub ratio: f64,
    /// 0: two separate feedback delays; 1: the joined room.
    pub couple: f64,
    pub sign: Sign,
    /// T60, seconds.
    pub decay_s: f64,
    /// Stretches the taps about the last (the delay's `Bbd::set_spread`).
    pub spread: f32,
    /// The chips' bias trimmer, −1..1.
    pub bias: f32,
    /// −1..1, the input tilt.
    pub tone: f32,
    /// Linear gain into the chips; the wet is scaled back by it.
    pub drive: f32,
    /// 0 the dry alone, 1 the wet alone.
    pub mix: f32,
    /// 0..1 of `WOBBLE_MAX_CENTS`.
    pub wobble: f32,
    pub wobble_rate_hz: f32,
    /// Each line's six output faders, A then B.
    pub taps: [[f32; TAPS]; 2],
    pub level: [f32; 2],
    /// −1 left .. 1 right.
    pub pan: [f32; 2],
    /// What a line feeds the room: its last tap, or its tap mix.
    pub ret: Return,
}

impl Default for Controls {
    /// Init: the joined room in the plan's terms.
    fn default() -> Self {
        let last = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        Self {
            size_s: 0.050,
            ratio: PHI,
            couple: 1.0,
            sign: Sign::Minus,
            decay_s: 2.0,
            spread: 1.0,
            bias: 0.0,
            tone: 0.0,
            drive: 1.0,
            mix: 0.5,
            wobble: 0.0,
            wobble_rate_hz: 0.5,
            taps: [last, last],
            level: [1.0, 1.0],
            pan: [-1.0, 1.0],
            ret: Return::Tail,
        }
    }
}

/// A one-pole follower.
#[derive(Debug, Clone, Copy)]
struct Smooth {
    v: f64,
    a: f64,
}

impl Smooth {
    fn new(v: f64, seconds: f64, sample_rate: f32) -> Self {
        Self {
            v,
            a: 1.0 - (-1.0 / (seconds * sample_rate as f64)).exp(),
        }
    }
    #[inline]
    fn next(&mut self, target: f64) -> f64 {
        self.v += self.a * (target - self.v);
        self.v
    }
}

/// A one-pole high-pass: the AC coupling.
#[derive(Debug, Clone, Copy)]
struct Coupling {
    a: f32,
    x1: f32,
    y1: f32,
}

impl Coupling {
    fn new(sample_rate: f32) -> Self {
        let rc = 1.0 / (TAU * COUPLING_HZ);
        let dt = 1.0 / sample_rate as f64;
        Self {
            a: (rc / (rc + dt)) as f32,
            x1: 0.0,
            y1: 0.0,
        }
    }
    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = flush(self.a * (self.y1 + x - self.x1));
        self.x1 = x;
        self.y1 = y;
        y
    }
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }
}

/// One line's own state beside its `Bbd`.
#[derive(Debug, Clone)]
struct LineState {
    tilt: Tilt,
    out: Coupling,
    take: Coupling,
    compander: Compander,
    tail_expander: Expander,
    takeoff: f32,
    /// The shape last held while the bank weighed at least `BANK_FLOOR`.
    held: [f32; TAPS],
    taps: [Smooth; TAPS],
    level: Smooth,
    pan: Smooth,
}

/// What one line hands the room after a sample, for tests and examples.
#[derive(Debug, Clone, Copy, Default)]
pub struct LineReading {
    pub clock_hz: f64,
    /// The loop delay the decay gain is set from, seconds.
    pub loop_s: f64,
    pub gain: f32,
}

pub struct Room {
    sample_rate: f32,
    shape: Shape,
    target: Controls,
    lines: [Bbd; 2],
    state: [LineState; 2],
    base_log2: Smooth,
    ratio_log2: Smooth,
    couple: Smooth,
    decay_log: Smooth,
    tone: Smooth,
    drive: Smooth,
    mix: Smooth,
    wobble: Smooth,
    wobble_phase: f64,
    readings: [LineReading; 2],
}

const SEEDS: [u32; 2] = [0x1234_5678, 0x9abc_def1];

fn stages_to_periods(stages: usize) -> f64 {
    // The device's own rounding (`bbd.rs`, `ticks_from_stages`).
    (((stages + STAGES_PER_CLOCK_PERIOD / 2) / STAGES_PER_CLOCK_PERIOD).max(1)) as f64
}

impl Room {
    /// Allocates (each `Bbd` its longest line); call at activation.
    pub fn new(sample_rate: f32, shape: Shape, c: &Controls) -> Self {
        let line = |i: usize| {
            let mut b = Bbd::new(shape.chip, SEEDS[i]);
            b.set_filter_mode(shape.filter);
            b
        };
        let state = |i: usize| LineState {
            tilt: Tilt::new(sample_rate),
            out: Coupling::new(sample_rate),
            take: Coupling::new(sample_rate),
            compander: Compander::new(sample_rate),
            tail_expander: Expander::new(sample_rate),
            takeoff: 0.0,
            held: Self::unit(&c.taps[i]).unwrap_or([0.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
            taps: c.taps[i].map(|t| Smooth::new(t.max(0.0) as f64, SMOOTH_S, sample_rate)),
            level: Smooth::new(c.level[i] as f64, SMOOTH_S, sample_rate),
            pan: Smooth::new(c.pan[i] as f64, SMOOTH_S, sample_rate),
        };
        Self {
            sample_rate,
            shape,
            target: *c,
            lines: [line(0), line(1)],
            state: [state(0), state(1)],
            base_log2: Smooth::new(
                Self::base_target(shape.chip, c.size_s),
                GLIDE_S,
                sample_rate,
            ),
            ratio_log2: Smooth::new(c.ratio.max(1e-3).log2(), GLIDE_S, sample_rate),
            couple: Smooth::new(c.couple, SMOOTH_S, sample_rate),
            decay_log: Smooth::new(c.decay_s.max(0.05).ln(), SMOOTH_S, sample_rate),
            tone: Smooth::new(c.tone as f64, SMOOTH_S, sample_rate),
            drive: Smooth::new(c.drive.max(1e-3) as f64, SMOOTH_S, sample_rate),
            mix: Smooth::new(c.mix as f64, SMOOTH_S, sample_rate),
            wobble: Smooth::new(c.wobble as f64, SMOOTH_S, sample_rate),
            wobble_phase: 0.0,
            readings: [LineReading::default(); 2],
        }
    }

    fn base_target(chip: Line, size_s: f64) -> f64 {
        (chip.stages() as f64 / (STAGES_PER_CLOCK_PERIOD as f64 * size_s.max(1e-4))).log2()
    }

    fn unit(u: &[f32; TAPS]) -> Option<[f32; TAPS]> {
        let n = u
            .iter()
            .map(|v| v.max(0.0) * v.max(0.0))
            .sum::<f32>()
            .sqrt();
        (n > 0.0).then(|| u.map(|v| v.max(0.0) / n))
    }

    pub fn set_controls(&mut self, c: &Controls) {
        self.target = *c;
    }

    /// A structural change. P1 clears the lines at once; P3 fades the wet around it.
    pub fn set_shape(&mut self, shape: Shape) {
        if shape == self.shape {
            return;
        }
        for (b, s) in self.lines.iter_mut().zip(self.state.iter_mut()) {
            b.set_line(shape.chip);
            b.set_filter_mode(shape.filter);
            s.compander.reset();
            s.tail_expander.reset();
            s.takeoff = 0.0;
        }
        self.shape = shape;
    }

    pub fn reset(&mut self) {
        for (b, s) in self.lines.iter_mut().zip(self.state.iter_mut()) {
            b.clear();
            s.tilt.reset();
            s.out.reset();
            s.take.reset();
            s.compander.reset();
            s.tail_expander.reset();
            s.takeoff = 0.0;
        }
        self.wobble_phase = 0.0;
    }

    /// The lines themselves, for tests and examples (the noiseless twin: `Bbd::silence_noise`, under
    /// the delay's `test-hooks`). Not for the plugin.
    #[doc(hidden)]
    pub fn lines_mut(&mut self) -> &mut [Bbd; 2] {
        &mut self.lines
    }

    /// Each line's clock, loop delay and gain as of the last sample.
    pub fn readings(&self) -> [LineReading; 2] {
        self.readings
    }

    pub fn shape(&self) -> Shape {
        self.shape
    }

    /// One host sample. `one_input`: the mono layout, whose one input feeds both lines.
    #[inline]
    pub fn process(&mut self, in_l: f32, in_r: f32, one_input: bool) -> (f32, f32) {
        let c = self.target;
        let sr = self.sample_rate as f64;
        let dry_l = finite_or(in_l, 0.0);
        let dry_r = if one_input {
            dry_l
        } else {
            finite_or(in_r, 0.0)
        };

        // The clocks: one base, A's, carrying Size, the glide and Wobble; B's derived from it.
        let ratio = 2f64.powf(self.ratio_log2.next(c.ratio.max(1e-3).log2()));
        let mut base_log2 = self
            .base_log2
            .next(Self::base_target(self.shape.chip, c.size_s));
        let depth = self.wobble.next(c.wobble.clamp(0.0, 1.0) as f64);
        if depth > 0.0 {
            base_log2 += depth * WOBBLE_MAX_CENTS / 1200.0 * (TAU * self.wobble_phase).sin();
        }
        self.wobble_phase = (self.wobble_phase + c.wobble_rate_hz.max(0.0) as f64 / sr).fract();
        let lo = CLOCK_MIN_HZ * 1f64.max(1.0 / ratio);
        // The faster line is also held under `HOST_CLOCK_MULTIPLE` × the host's rate: past it the
        // tracking filters sit far above the host's Nyquist, the line's output is sampled with
        // energy there, and what folds back regenerates (P1: the MN3011 at 8 ms never decayed).
        let hi = CLOCK_MAX_HZ.min(HOST_CLOCK_MULTIPLE * sr) * 1f64.min(1.0 / ratio);
        let fa = 2f64.powf(base_log2).clamp(lo, hi.max(lo));
        let clocks = [fa, fa * ratio];

        let decay_s = self.decay_log.next(c.decay_s.max(0.05).ln()).exp();
        let m = matrix(self.couple.next(c.couple.clamp(0.0, 1.0)), c.sign);
        let tone = self.tone.next(c.tone as f64) as f32;
        let drive = self.drive.next(c.drive.max(1e-3) as f64) as f32;
        let mix = self.mix.next(c.mix.clamp(0.0, 1.0) as f64) as f32;
        let tap_stages = self.shape.chip.tap_stages(c.spread.clamp(0.0, 2.0));
        let need_tail = c.ret == Return::Tail;

        // Each line's bank, continuous in its faders and never closed; its output gain; its gain g.
        let mut out_gain = [0f32; 2];
        let mut g = [0f32; 2];
        let mut takeoff_scale = [1f32; 2];
        for i in 0..2 {
            let s = &mut self.state[i];
            let u: [f32; TAPS] =
                std::array::from_fn(|k| s.taps[k].next(c.taps[i][k].max(0.0) as f64) as f32);
            let norm = u.iter().map(|v| v * v).sum::<f32>().sqrt();
            if norm >= BANK_FLOOR {
                s.held = u.map(|v| v / norm);
            }
            let w = (norm / BANK_FLOOR).min(1.0);
            let bank: [f32; TAPS] = std::array::from_fn(|k| {
                let own = if norm > 0.0 { u[k] / norm } else { 0.0 };
                w * own + (1.0 - w) * s.held[k]
            });
            self.lines[i].set_tap_gains(bank);
            self.lines[i].set_spread(c.spread);
            self.lines[i].set_bias(c.bias);
            out_gain[i] = norm.min(1.0) * s.level.next(c.level[i].max(0.0) as f64) as f32;

            // The loop delay g is set from: the last tap's under Return Tail. Under Return Mix the
            // takeoff is the bank's weighted average (below), so its low-frequency mode loops at the
            // amplitude-weighted mean of the taps' delays; a provisional law P1 measures and refits.
            let sum: f32 = bank.iter().sum();
            let periods = if need_tail {
                stages_to_periods(tap_stages[TAPS - 1])
            } else {
                (0..TAPS)
                    .map(|k| bank[k] / sum * stages_to_periods(tap_stages[k]) as f32)
                    .sum::<f32>() as f64
            };
            // The `Bbd` normalises its mix by √Σb², which holds the level of uncorrelated taps; at
            // low frequencies the taps carry one signal and sum coherently, to Σb/√Σb² (√6 with six
            // open), which would put the loop gain over one. Under Return Mix the takeoff is scaled
            // back to the weighted average, so its loop gain there is g's, as the delay's
            // `effective_taps` keeps its own.
            takeoff_scale[i] = if need_tail {
                1.0
            } else {
                bank.iter().map(|b| b * b).sum::<f32>().sqrt() / sum
            };
            let loop_s = periods / clocks[i];
            // Jot's gain, divided by the chip's slope at rest (Bias tips it either side of one, which
            // would shorten or lengthen the room), and held under the steepest slope the curve can
            // reach, which would otherwise leave a loud input ringing on at long decays and small
            // sizes (P1's stability cases, NOTES.md).
            let (rest, steepest) = chip_slopes(self.shape.chip, c.bias);
            let jot = 10f64.powf(-3.0 * loop_s / decay_s) / rest;
            g[i] = jot.min((1.0 - CEILING_MARGIN) / steepest) as f32;
            self.readings[i] = LineReading {
                clock_hz: clocks[i],
                loop_s,
                gain: g[i],
            };
        }

        let returns = [g[0] * self.state[0].takeoff, g[1] * self.state[1].takeoff];
        let inputs = [dry_l, dry_r];
        let (mut wet_l, mut wet_r) = (0f32, 0f32);
        for i in 0..2 {
            let s = &mut self.state[i];
            let x = s.tilt.process(inputs[i], tone) * drive;
            let fb = m[i][0] as f32 * returns[0] + m[i][1] as f32 * returns[1];
            let mut into = finite_or(x + fb, 0.0);
            if self.shape.noise == Noise::Compander {
                into = s.compander.compress(into);
            }
            let (mut mixed, mut tail) =
                self.lines[i].process(into, Clock::from_hz(clocks[i]), 1.0 / sr, need_tail);
            if self.shape.noise == Noise::Compander {
                mixed = s.compander.expand(mixed);
                tail = if need_tail {
                    s.tail_expander.process(tail)
                } else {
                    mixed
                };
            }
            s.takeoff = s.take.process(tail * takeoff_scale[i]);
            let wet = s.out.process(mixed) * out_gain[i] / drive;
            let angle = (s.pan.next(c.pan[i].clamp(-1.0, 1.0) as f64) + 1.0) * FRAC_PI_4;
            wet_l += wet * angle.cos() as f32;
            wet_r += wet * angle.sin() as f32;
        }

        (
            flush((1.0 - mix) * dry_l + mix * wet_l),
            flush((1.0 - mix) * dry_r + mix * wet_r),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: f32 = 48_000.0;

    fn silent(room: &mut Room) {
        for l in room.lines_mut() {
            l.silence_noise();
        }
    }

    /// Render `n` samples of an impulse (left only, or both) through a fresh room.
    fn impulse(c: &Controls, n: usize, stereo_left_only: bool) -> (Vec<f32>, Vec<f32>) {
        let mut room = Room::new(FS, Shape::default(), c);
        silent(&mut room);
        let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..n {
            let x = if i == 0 { 0.5 } else { 0.0 };
            let (a, b) = room.process(x, 0.0, !stereo_left_only);
            l.push(a);
            r.push(b);
        }
        (l, r)
    }

    #[test]
    fn b_runs_at_ratio_times_a_and_a_at_size() {
        for ratio in [1.0, 1.5, PHI, 2.0] {
            let c = Controls {
                ratio,
                ..Controls::default()
            };
            let mut room = Room::new(FS, Shape::default(), &c);
            room.process(0.0, 0.0, true);
            let [a, b] = room.readings();
            assert!((b.clock_hz / a.clock_hz - ratio).abs() < 1e-9, "{ratio}");
            assert!((a.loop_s - 0.050).abs() < 1e-4, "{}", a.loop_s);
        }
    }

    #[test]
    fn an_impulse_comes_back_from_a_at_its_last_tap() {
        // Couple 0, wet alone, B silent: A's first echo is at its loop delay, filters' delay aside.
        let c = Controls {
            couple: 0.0,
            mix: 1.0,
            level: [1.0, 0.0],
            ..Controls::default()
        };
        let (l, _) = impulse(&c, 6000, true);
        let peak = l
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .unwrap()
            .0;
        let ms = peak as f64 / FS as f64 * 1e3;
        assert!((ms - 50.0).abs() < 1.0, "first echo at {ms} ms");
    }

    #[test]
    fn couple_zero_keeps_the_lines_apart() {
        // Stereo, the right input silent, noise off: nothing reaches B.
        let c = Controls {
            couple: 0.0,
            mix: 1.0,
            ..Controls::default()
        };
        let (_, r) = impulse(&c, 24_000, true);
        assert!(
            r.iter().all(|v| *v == 0.0),
            "B carried {}",
            r.iter().fold(0f32, |m, v| m.max(v.abs()))
        );
    }

    #[test]
    fn level_acts_on_the_output_only() {
        let a = Controls {
            mix: 1.0,
            ..Controls::default()
        };
        let b = Controls {
            level: [1.0, 0.0],
            ..a
        };
        let (la, _) = impulse(&a, 24_000, false);
        let (lb, _) = impulse(&b, 24_000, false);
        let worst = la
            .iter()
            .zip(&lb)
            .fold(0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(worst < 1e-6, "A's wet moved by {worst}");
    }

    #[test]
    fn the_faders_never_change_the_room() {
        // B's faders all down: B is silent in the output, A's wet is unchanged.
        let open = Controls {
            mix: 1.0,
            ..Controls::default()
        };
        let mut closed = open;
        closed.taps[1] = [0.0; TAPS];
        let (la, _) = impulse(&open, 24_000, false);
        let (lb, rb) = impulse(&closed, 24_000, false);
        let worst = la
            .iter()
            .zip(&lb)
            .fold(0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(worst < 1e-6, "A's wet moved by {worst}");
        assert!(rb.iter().all(|v| v.abs() < 1e-9));
    }

    #[test]
    fn reopening_a_different_tap_glides() {
        // A live coupled tail; B's bank closed on tap 6, then tap 1 raised from zero, Return Mix
        // (the case where the bank feeds the loop): no step in the wet.
        // A step in B's takeoff would reach A's wet through the matrix as a click, so A's largest
        // sample-to-sample move while tap 1 rises must not exceed its own before the change, when
        // the tail was louder; and B, fading in, moves no more than A did.
        let mut c = Controls {
            ret: Return::Mix,
            mix: 1.0,
            decay_s: 4.0,
            ..Controls::default()
        };
        let mut room = Room::new(FS, Shape::default(), &c);
        silent(&mut room);
        let (mut prev_l, mut prev_r) = (0f32, 0f32);
        let (mut a_before, mut a_during, mut b_during) = (0f32, 0f32, 0f32);
        let mut rng = 0x2468_ace1u32;
        for n in 0..72_000 {
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            let x = if n < 4_800 {
                (rng as f32 / u32::MAX as f32 - 0.5) * 0.5
            } else {
                0.0
            };
            if n == 12_000 {
                c.taps[1] = [0.0; TAPS];
                room.set_controls(&c);
            }
            if n >= 48_000 {
                c.taps[1][0] = (n - 48_000) as f32 / 24_000.0;
                room.set_controls(&c);
            }
            let (l, r) = room.process(x, x, false);
            let (dl, dr) = ((l - prev_l).abs(), (r - prev_r).abs());
            if (24_000..48_000).contains(&n) {
                a_before = a_before.max(dl);
            } else if n >= 48_000 {
                a_during = a_during.max(dl);
                b_during = b_during.max(dr);
            }
            prev_l = l;
            prev_r = r;
        }
        assert!(
            a_during <= a_before,
            "A moved {a_during} while tap 1 rose, {a_before} before"
        );
        assert!(
            b_during <= a_before,
            "B moved {b_during} fading in, A {a_before} before"
        );
    }

    #[test]
    fn bounded_and_finite_at_the_extremes() {
        let mut rng = mxm_rng::Xorshift32::new(7);
        for chip in [Line::S1024, Line::S3328, Line::S4096] {
            for filter in [FilterMode::Tracking, FilterMode::Fixed] {
                for sign in [Sign::Minus, Sign::Plus] {
                    let c = Controls {
                        size_s: 0.008,
                        ratio: 4.0,
                        decay_s: 20.0,
                        drive: 8.0,
                        bias: 1.0,
                        wobble: 1.0,
                        wobble_rate_hz: 7.0,
                        sign,
                        taps: [[1.0; TAPS]; 2],
                        ..Controls::default()
                    };
                    let shape = Shape {
                        chip,
                        filter,
                        noise: Noise::Plain,
                    };
                    let mut room = Room::new(FS, shape, &c);
                    for n in 0..48_000 {
                        let x = if n < 24_000 {
                            rng.bipolar_f32()
                        } else {
                            f32::NAN
                        };
                        let (l, r) = room.process(x, -x, false);
                        assert!(l.is_finite() && r.is_finite() && l.abs() < 50.0 && r.abs() < 50.0);
                    }
                }
            }
        }
    }
}
