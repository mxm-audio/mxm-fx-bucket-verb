//! The room: two of the delay's lines, their taps, the clocks, the decay gains and the matrix.
//!
//! With the activity contract (ops' `plans/plan-mxm-fx-bucket-verb.md`, P3): Mix at zero is Off, the
//! dry to the bit and no core run; a room with nothing to do is Idle; a tail parks on the snap's
//! calibrated wait after the input stops; a structural change fades the wet out and back in.

use mxm_bucket_delay_dsp::bbd::{
    BIAS_OFFSET, BIAS_THD_MULTIPLIER, FilterMode, STAGES_PER_CLOCK_PERIOD, TAPS, nonlinearity,
};
use mxm_bucket_delay_dsp::unit::{FADE_S, SNAP_HOLD_S, SNAP_LEVEL};
use mxm_bucket_delay_dsp::{Bbd, CLOCK_MAX_HZ, CLOCK_MIN_HZ, Clock, Line};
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

/// How often the controls' values are set, in samples: the clocks, gains, matrix, banks and pans
/// glide in steps this long (a third of a millisecond at 48 kHz, under two cents of Wobble's clock a
/// step), sparing the exponentials, powers and sines a sample. Mix and the fades stay per sample.
/// **Chosen**, against `examples/bucket_verb_cpu_spike.rs`.
pub const CONTROL_EVERY: usize = 16;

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

/// The snap's K: once the input has stayed under `SNAP_LEVEL` for `K · T_max + lap_max + SNAP_HOLD_S`
/// (`T_max` the largest Decay the quiet has seen, `lap_max` the longest lap), the wet fades out and
/// the lines stop. **Measured** by `examples/bucket_verb_snap_calibration.rs`, its harness: the
/// smallest multiple of `T_max` from which every case's residual (noise off) stays 10 dB under the
/// floor at its own settings, 1.62, times 1.25 for headroom (NOTES.md). Rerun it after any change to
/// the loop, and move this with it.
pub const SNAP_K: f64 = 2.025;

/// The mix under which a room headed for zero is Off: from there the output is the dry to the bit.
const OFF_MIX: f64 = 1e-4;

/// What the room is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// Processing: the lines run, the wet is heard.
    Running,
    /// Nothing to do: the lines are empty and stopped, the core is not run, the dry passes at its
    /// share of Mix. Any input over `SNAP_LEVEL` wakes it.
    Idle,
    /// Mix at zero: the dry to the bit, the lines emptied, the core not run.
    Off,
}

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
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            chip: Line::S3328,
            filter: FilterMode::Tracking,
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
    takeoff: f32,
    /// The shape last held while the bank weighed at least `BANK_FLOOR`.
    held: [f32; TAPS],
    taps: [Smooth; TAPS],
    level: Smooth,
    pan: Smooth,
}

/// One line's delays in force: its clock after the clamps, and the delay of each of its six taps,
/// first to last, in seconds. The last is the line's loop delay, the one its decay gain is set from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineDelays {
    pub clock_hz: f64,
    pub taps_s: [f64; TAPS],
}

/// **Both lines' delays in force**, A then B: where the clocks settle for this chip, Size, Ratio
/// and Spread at this host rate, after the clamps the room applies (the driver's range on the base
/// clock, and the faster line held under `HOST_CLOCK_MULTIPLE` × the host's rate), without Wobble's
/// movement or the glide toward them.
///
/// **Read-only and pure**: it runs the arithmetic `Room::control` runs, through the same
/// `base_clock_range` and the device's own tap rounding, so a display drawn from it and the sound
/// cannot disagree (the brief, §8), and it answers while the room is Idle or Off, when
/// [`Room::readings`] holds still.
pub fn delays_in_force(
    chip: Line,
    size_s: f64,
    ratio: f64,
    spread: f32,
    sample_rate: f32,
) -> [LineDelays; 2] {
    let ratio = 2f64.powf(ratio.max(1e-3).log2());
    let (lo, hi) = base_clock_range(ratio, sample_rate as f64);
    let fa = 2f64.powf(Room::base_target(chip, size_s)).clamp(lo, hi);
    let stages = chip.tap_stages(spread.clamp(0.0, 2.0));
    [fa, fa * ratio].map(|clock_hz| LineDelays {
        clock_hz,
        taps_s: stages.map(|s| stages_to_periods(s) / clock_hz),
    })
}

/// The range the base clock, A's, is held in at this Ratio and host rate: the driver's range taken
/// in by Ratio so B never needs a clamp of its own, and the faster line held under
/// `HOST_CLOCK_MULTIPLE` × the host's rate.
fn base_clock_range(ratio: f64, sample_rate: f64) -> (f64, f64) {
    let lo = CLOCK_MIN_HZ * 1f64.max(1.0 / ratio);
    // The faster line is also held under `HOST_CLOCK_MULTIPLE` × the host's rate: past it the
    // tracking filters sit far above the host's Nyquist, the line's output is sampled with energy
    // there, and what folds back regenerates (P1: the MN3011 at 8 ms never decayed).
    let hi = CLOCK_MAX_HZ.min(HOST_CLOCK_MULTIPLE * sample_rate) * 1f64.min(1.0 / ratio);
    (lo, hi.max(lo))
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
    activity: Activity,
    /// The wet's fade, 0..1, and where it is heading.
    fade: f32,
    fade_to: f32,
    /// The snap's fade is under way.
    parking: bool,
    /// A structural change waiting for the fade to reach zero.
    pending: Option<Shape>,
    /// How long the input has stayed under `SNAP_LEVEL`, and the largest Decay and lap it has seen.
    quiet_s: f64,
    t_max: f64,
    lap_max: f64,
    /// Off only in measuring harnesses: the room then never parks and never idles.
    snap: bool,
    /// The values the controls set, and the samples until they are set again.
    ctl: Ctl,
    ctl_count: usize,
}

/// What `Room::control` sets for the samples until it runs again.
#[derive(Debug, Clone, Copy, Default)]
struct Ctl {
    clocks: [f64; 2],
    decay_s: f64,
    g: [f32; 2],
    m: [[f32; 2]; 2],
    tone: f32,
    drive: f32,
    out_gain: [f32; 2],
    /// Each line's gains into left and right.
    pan: [[f32; 2]; 2],
}

const SEEDS: [u32; 2] = [0x1234_5678, 0x9abc_def1];

fn stages_to_periods(stages: usize) -> f64 {
    // The device's own rounding (`bbd.rs`, `ticks_from_stages`).
    (((stages + STAGES_PER_CLOCK_PERIOD / 2) / STAGES_PER_CLOCK_PERIOD).max(1)) as f64
}

impl Room {
    /// Allocates (each `Bbd` its longest line); call at activation.
    pub fn new(sample_rate: f32, shape: Shape, c: &Controls) -> Self {
        let control_rate = sample_rate / CONTROL_EVERY as f32;
        let line = |i: usize| {
            let mut b = Bbd::new(shape.chip, SEEDS[i]);
            b.set_filter_mode(shape.filter);
            b
        };
        let state = |i: usize| LineState {
            tilt: Tilt::new(sample_rate),
            out: Coupling::new(sample_rate),
            take: Coupling::new(sample_rate),
            takeoff: 0.0,
            held: Self::unit(&c.taps[i]).unwrap_or([0.0, 0.0, 0.0, 0.0, 0.0, 1.0]),
            taps: c.taps[i].map(|t| Smooth::new(t.max(0.0) as f64, SMOOTH_S, control_rate)),
            level: Smooth::new(c.level[i] as f64, SMOOTH_S, control_rate),
            pan: Smooth::new(c.pan[i] as f64, SMOOTH_S, control_rate),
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
                control_rate,
            ),
            ratio_log2: Smooth::new(c.ratio.max(1e-3).log2(), GLIDE_S, control_rate),
            couple: Smooth::new(c.couple, SMOOTH_S, control_rate),
            decay_log: Smooth::new(c.decay_s.max(0.05).ln(), SMOOTH_S, control_rate),
            tone: Smooth::new(c.tone as f64, SMOOTH_S, control_rate),
            drive: Smooth::new(c.drive.max(1e-3) as f64, SMOOTH_S, control_rate),
            mix: Smooth::new(c.mix as f64, SMOOTH_S, sample_rate),
            wobble: Smooth::new(c.wobble as f64, SMOOTH_S, control_rate),
            wobble_phase: 0.0,
            readings: [LineReading::default(); 2],
            activity: Activity::Idle,
            fade: 1.0,
            fade_to: 1.0,
            parking: false,
            pending: None,
            quiet_s: 0.0,
            t_max: c.decay_s,
            lap_max: 0.0,
            snap: true,
            ctl: Ctl::default(),
            ctl_count: 0,
        }
    }

    /// **For measuring harnesses only** (P1's stability cases and the snap's calibration measure with
    /// the snap disabled): off, the room wakes now and never parks or idles. Not for the plugin.
    #[doc(hidden)]
    pub fn set_snap(&mut self, on: bool) {
        self.snap = on;
        if !on && self.activity == Activity::Idle {
            self.wake();
        }
    }

    /// Every smoother but Mix's at its target: on waking, whatever the lines held is gone, so nothing
    /// is heard jumping. Mix keeps its own, since it weighs the dry.
    fn settle(&mut self) {
        let c = self.target;
        self.base_log2.v = Self::base_target(self.shape.chip, c.size_s);
        self.ratio_log2.v = c.ratio.max(1e-3).log2();
        self.couple.v = c.couple.clamp(0.0, 1.0);
        self.decay_log.v = c.decay_s.max(0.05).ln();
        self.tone.v = c.tone as f64;
        self.drive.v = c.drive.max(1e-3) as f64;
        self.wobble.v = c.wobble.clamp(0.0, 1.0) as f64;
        for (i, s) in self.state.iter_mut().enumerate() {
            for (k, t) in s.taps.iter_mut().enumerate() {
                t.v = c.taps[i][k].max(0.0) as f64;
            }
            s.level.v = c.level[i].max(0.0) as f64;
            s.pan.v = c.pan[i].clamp(-1.0, 1.0) as f64;
        }
    }

    /// Empty the lines and everything after them, and apply a waiting structural change.
    fn empty(&mut self) {
        if let Some(shape) = self.pending.take() {
            for b in self.lines.iter_mut() {
                b.set_line(shape.chip);
                b.set_filter_mode(shape.filter);
            }
            self.shape = shape;
        }
        for (b, s) in self.lines.iter_mut().zip(self.state.iter_mut()) {
            b.clear();
            s.tilt.reset();
            s.out.reset();
            s.take.reset();
            s.takeoff = 0.0;
        }
        self.wobble_phase = 0.0;
        self.parking = false;
        self.quiet_s = 0.0;
    }

    fn wake(&mut self) {
        self.settle();
        self.ctl_count = 0;
        self.activity = Activity::Running;
        self.fade = 1.0;
        self.fade_to = 1.0;
        self.quiet_s = 0.0;
    }

    pub fn activity(&self) -> Activity {
        self.activity
    }

    /// Whether the room runs none of its core: Idle or Off. The plugin reports a status the host may
    /// sleep on.
    pub fn is_quiet(&self) -> bool {
        self.activity != Activity::Running
    }

    /// The snap's wait in force: `SNAP_K · T_max + lap_max + SNAP_HOLD_S`.
    fn wait_s(&self) -> f64 {
        SNAP_K * self.t_max + self.lap_max + SNAP_HOLD_S as f64
    }

    /// The host's tail, counted from now: the snap's remaining wait plus the fade, so the host's tail
    /// ends where the fade does. Zero while Idle or Off.
    pub fn tail_samples(&self) -> u32 {
        if self.activity != Activity::Running {
            return 0;
        }
        let fade_s = if self.parking {
            self.fade as f64 * FADE_S as f64
        } else {
            (self.wait_s() - self.quiet_s).max(0.0) + FADE_S as f64
        };
        (fade_s * self.sample_rate as f64).ceil() as u32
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

    /// A structural change: while the room runs, the wet fades out, the lines take the new chip or
    /// filters empty, and the wet fades back in; while it is Idle or Off it applies at once.
    pub fn set_shape(&mut self, shape: Shape) {
        if shape == self.shape && self.pending.is_none() {
            return;
        }
        self.pending = Some(shape);
        if self.activity == Activity::Running {
            self.fade_to = 0.0;
        } else {
            self.empty();
        }
    }

    /// Clear everything the room holds: it is Idle, as a new one is.
    pub fn reset(&mut self) {
        self.empty();
        self.activity = Activity::Idle;
        self.fade = 1.0;
        self.fade_to = 1.0;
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

    /// Every value the controls set, once each `CONTROL_EVERY` samples: the clocks, the gains, the
    /// matrix, the banks, the pans. Their smoothers step at that rate with their time constants kept.
    fn control(&mut self) {
        let c = self.target;
        let sr = self.sample_rate as f64;
        // The clocks: one base, A's, carrying Size, the glide and Wobble; B's derived from it.
        let ratio = 2f64.powf(self.ratio_log2.next(c.ratio.max(1e-3).log2()));
        let mut base_log2 = self
            .base_log2
            .next(Self::base_target(self.shape.chip, c.size_s));
        let depth = self.wobble.next(c.wobble.clamp(0.0, 1.0) as f64);
        if depth > 0.0 {
            base_log2 += depth * WOBBLE_MAX_CENTS / 1200.0 * (TAU * self.wobble_phase).sin();
        }
        self.wobble_phase = (self.wobble_phase
            + c.wobble_rate_hz.max(0.0) as f64 * CONTROL_EVERY as f64 / sr)
            .fract();
        let (lo, hi) = base_clock_range(ratio, sr);
        let fa = 2f64.powf(base_log2).clamp(lo, hi);
        let clocks = [fa, fa * ratio];

        let decay_s = self.decay_log.next(c.decay_s.max(0.05).ln()).exp();
        let m = matrix(self.couple.next(c.couple.clamp(0.0, 1.0)), c.sign);
        let tap_stages = self.shape.chip.tap_stages(c.spread.clamp(0.0, 2.0));
        // Jot's gain is divided by the chip's slope at rest (Bias tips it either side of one, which
        // would shorten or lengthen the room) and held under the steepest slope the curve can
        // reach, which would otherwise leave a loud input ringing on at long decays and small sizes
        // (P1's stability cases, NOTES.md).
        let (rest, steepest) = chip_slopes(self.shape.chip, c.bias);

        let mut k = Ctl {
            clocks,
            decay_s,
            m: [
                [m[0][0] as f32, m[0][1] as f32],
                [m[1][0] as f32, m[1][1] as f32],
            ],
            tone: self.tone.next(c.tone as f64) as f32,
            drive: self.drive.next(c.drive.max(1e-3) as f64) as f32,
            ..Ctl::default()
        };
        // The two lines' state, `Bbd`, clock, faders and readings are indexed together.
        #[allow(clippy::needless_range_loop)]
        for i in 0..2 {
            let s = &mut self.state[i];
            // The bank, continuous in its faders and never closed.
            let u: [f32; TAPS] =
                std::array::from_fn(|t| s.taps[t].next(c.taps[i][t].max(0.0) as f64) as f32);
            let norm = u.iter().map(|v| v * v).sum::<f32>().sqrt();
            if norm >= BANK_FLOOR {
                s.held = u.map(|v| v / norm);
            }
            let w = (norm / BANK_FLOOR).min(1.0);
            let bank: [f32; TAPS] = std::array::from_fn(|t| {
                let own = if norm > 0.0 { u[t] / norm } else { 0.0 };
                w * own + (1.0 - w) * s.held[t]
            });
            self.lines[i].set_tap_gains(bank);
            self.lines[i].set_spread(c.spread);
            self.lines[i].set_bias(c.bias);
            k.out_gain[i] = norm.min(1.0) * s.level.next(c.level[i].max(0.0) as f64) as f32;
            let angle = (s.pan.next(c.pan[i].clamp(-1.0, 1.0) as f64) + 1.0) * FRAC_PI_4;
            k.pan[i] = [angle.cos() as f32, angle.sin() as f32];

            // The room is fed each line's last tap, the line's whole length: the loop delay g is
            // set from. The taps go to the output alone (NOTES.md, *The room is fed the last tap*).
            let loop_s = stages_to_periods(tap_stages[TAPS - 1]) / clocks[i];
            let jot = 10f64.powf(-3.0 * loop_s / decay_s) / rest;
            k.g[i] = jot.min((1.0 - CEILING_MARGIN) / steepest) as f32;
            self.readings[i] = LineReading {
                clock_hz: clocks[i],
                loop_s,
                gain: k.g[i],
            };
        }
        self.ctl = k;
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
        let mix_target = c.mix.clamp(0.0, 1.0) as f64;
        let loud = dry_l.abs() > SNAP_LEVEL || dry_r.abs() > SNAP_LEVEL;

        // Off: Mix at zero is the dry to the bit, the lines emptied, the core not run.
        if self.activity == Activity::Off {
            if mix_target == 0.0 {
                return (dry_l, dry_r);
            }
            self.wake();
        }
        // Idle: nothing in the lines and nothing coming in.
        if self.activity == Activity::Idle {
            if !loud && self.snap {
                let mix = self.mix.next(mix_target) as f32;
                if mix_target == 0.0 && (mix as f64) < OFF_MIX {
                    self.mix.v = 0.0;
                    self.activity = Activity::Off;
                    return (dry_l, dry_r);
                }
                return (flush((1.0 - mix) * dry_l), flush((1.0 - mix) * dry_r));
            }
            self.wake();
        }

        if self.ctl_count == 0 {
            self.control();
        }
        self.ctl_count = (self.ctl_count + 1) % CONTROL_EVERY;
        let k = self.ctl;
        let mix = self.mix.next(mix_target) as f32;

        let returns = [
            k.g[0] * self.state[0].takeoff,
            k.g[1] * self.state[1].takeoff,
        ];
        let inputs = [dry_l, dry_r];
        let (mut wet_l, mut wet_r) = (0f32, 0f32);
        // The two lines' state, `Bbd`, input and controls are indexed together.
        #[allow(clippy::needless_range_loop)]
        for i in 0..2 {
            let s = &mut self.state[i];
            let x = s.tilt.process(inputs[i], k.tone) * k.drive;
            let fb = k.m[i][0] * returns[0] + k.m[i][1] * returns[1];
            let into = finite_or(x + fb, 0.0);
            let (mixed, tail) =
                self.lines[i].process(into, Clock::from_hz(k.clocks[i]), 1.0 / sr, true);
            s.takeoff = s.take.process(tail);
            let wet = s.out.process(mixed) * k.out_gain[i] / k.drive * self.fade;
            wet_l += wet * k.pan[i][0];
            wet_r += wet * k.pan[i][1];
        }

        let out = (
            flush((1.0 - mix) * dry_l + mix * wet_l),
            flush((1.0 - mix) * dry_r + mix * wet_r),
        );

        // The snap, judged over the quiet, never at the controls now (the delay's rule): the
        // largest Decay and the longest lap the quiet has seen.
        let lap = self.readings[0].loop_s.max(self.readings[1].loop_s);
        if loud {
            self.quiet_s = 0.0;
            self.t_max = k.decay_s;
            self.lap_max = lap;
            if self.parking {
                self.parking = false;
                self.fade_to = if self.pending.is_some() { 0.0 } else { 1.0 };
            }
        } else {
            self.quiet_s += 1.0 / sr;
            self.t_max = self.t_max.max(k.decay_s);
            self.lap_max = self.lap_max.max(lap);
            if self.snap && !self.parking && self.quiet_s > self.wait_s() {
                self.parking = true;
                self.fade_to = 0.0;
            }
        }

        // The fade: toward its target, and at zero the change it was for.
        let step = (1.0 / (FADE_S as f64 * sr)) as f32;
        self.fade = if self.fade < self.fade_to {
            (self.fade + step).min(self.fade_to)
        } else {
            (self.fade - step).max(self.fade_to)
        };
        if self.fade == 0.0 {
            if self.parking {
                self.empty();
                self.activity = Activity::Idle;
                self.fade = 1.0;
                self.fade_to = 1.0;
            } else if self.pending.is_some() {
                self.empty();
                self.fade_to = 1.0;
            }
        }
        if mix_target == 0.0 && (mix as f64) < OFF_MIX {
            self.empty();
            self.mix.v = 0.0;
            self.activity = Activity::Off;
            self.fade = 1.0;
            self.fade_to = 1.0;
        }
        out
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
            room.process(0.1, 0.1, true);
            let [a, b] = room.readings();
            assert!((b.clock_hz / a.clock_hz - ratio).abs() < 1e-9, "{ratio}");
            assert!((a.loop_s - 0.050).abs() < 1e-4, "{}", a.loop_s);
        }
    }

    /// **The delays in force are the room's own**: at every chip, across Size, Ratio and Spread,
    /// and where the clamps bind (a small room held under 3.5 × the host's rate, a long ratio held
    /// at the driver's floor), the pure function names the clocks and loop delays a running room
    /// reports, and each tap's delay is its stages rounded to clock periods as the device rounds
    /// them.
    #[test]
    fn the_delays_in_force_are_the_rooms() {
        for chip in [Line::S1024, Line::S3328, Line::S4096] {
            for (size_s, ratio) in [
                (0.050, PHI),
                (0.005, PHI),
                (0.005, 4.0),
                (0.250, 0.25),
                (0.250, 4.0),
                (0.020, 1.5),
            ] {
                for spread in [0.0, 1.0, 2.0] {
                    for rate in [44_100.0, 48_000.0, 96_000.0] {
                        let c = Controls {
                            size_s,
                            ratio,
                            spread,
                            ..Controls::default()
                        };
                        let mut room = Room::new(
                            rate,
                            Shape {
                                chip,
                                ..Shape::default()
                            },
                            &c,
                        );
                        room.process(0.1, 0.1, true);
                        let read = room.readings();
                        let delays = delays_in_force(chip, size_s, ratio, spread, rate);
                        let stages = chip.tap_stages(spread);
                        for line in 0..2 {
                            let what = format!("{chip:?} {size_s} s ×{ratio} {spread} {rate} Hz");
                            let d = delays[line];
                            assert_eq!(d.clock_hz, read[line].clock_hz, "{what}: clock {line}");
                            assert_eq!(d.taps_s[TAPS - 1], read[line].loop_s, "{what}: loop");
                            // Where an impulse arrives through the running line
                            // (`tests/verification.rs`, `the_delay_law_holds_per_tap_at_every_rate`).
                            for (t, (&tap_s, &s)) in d.taps_s.iter().zip(&stages).enumerate() {
                                let periods = s.div_ceil(STAGES_PER_CLOCK_PERIOD).max(1);
                                assert!(
                                    (tap_s - periods as f64 / d.clock_hz).abs() < 1e-15,
                                    "{what}: tap {t}"
                                );
                            }
                        }
                        // Where it binds, the clamp is the room's: A's loop is not the knob.
                        let host_bound = HOST_CLOCK_MULTIPLE * rate as f64;
                        let fastest = delays[0].clock_hz.max(delays[1].clock_hz);
                        assert!(fastest <= host_bound.min(CLOCK_MAX_HZ) * (1.0 + 1e-12));
                        let slowest = delays[0].clock_hz.min(delays[1].clock_hz);
                        assert!(slowest >= CLOCK_MIN_HZ * (1.0 - 1e-12));
                    }
                }
            }
        }
        // The two clamps named in the brief, §5 (Size): a 5 ms room on the 3328 at Ratio φ and
        // 48 kHz is held near 16 ms, its faster line at 3.5 × the host's rate.
        let [a, b] = delays_in_force(Line::S3328, 0.005, PHI, 1.0, 48_000.0);
        assert!((a.taps_s[TAPS - 1] - 0.016).abs() < 2e-4, "{a:?}");
        assert!((b.clock_hz - 3.5 * 48_000.0).abs() < 1e-6, "{b:?}");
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
        // A live coupled tail; B's bank closed on tap 6, then tap 1 raised from zero: no step in
        // the wet. A step in B's takeoff would reach A's wet through the matrix as a click, so A's
        // largest sample-to-sample move while tap 1 rises must not exceed its own before the
        // change, when the tail was louder; and B, fading in, moves no more than A did.
        let mut c = Controls {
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
                    let shape = Shape { chip, filter };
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
