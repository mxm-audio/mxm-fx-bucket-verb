//! Parameter definitions: the brief's §5 (`docs/briefs/mxm-fx-bucket-verb.md`), thirty-two of them,
//! and §12's fifty for the movement: two LFOs, the tap motion, and the routes (`crate::routes`).
//!
//! Every `#[id]` here is **permanent** from the plugin's first commit. Changing one breaks every
//! saved project and preset that used the plugin, so ids are part of the public interface.
//!
//! # The DSP smooths, so nothing here does
//!
//! `Room` (`crates/mxm-fx-bucket-verb-dsp`) takes targets and follows them itself: Size and Ratio
//! glide, because the clock is the pitch of what the lines hold, every other continuous control is
//! smoothed there, a route's amount too, and Chip and Filter fade the wet out and back in. A smoother
//! here would be a second one, so no parameter smooths, as in mxm-classic-verb.
//!
//! # The ranges are the DSP's travels
//!
//! **The ten targets' ranges are declared once, in the DSP** (`mxm_fx_bucket_verb_dsp::travel`), and
//! built here from it ([`range`]): the room moves a modulated target along the same travel, so a
//! route's amount and the knob it moves cannot disagree. The brief's "log" curves (Size, Ratio,
//! Decay, the rates) are its power skew with the range's geometric mean at the middle of the travel
//! (`Travel::log`): Decay's middle is its 2 s, Ratio's is 1.

use mxm_fx_bucket_verb_dsp::routing::target;
use mxm_fx_bucket_verb_dsp::travel::{self, Travel};
use mxm_fx_bucket_verb_dsp::{FilterMode, Line, PHI, Sign, TAPS};
use mxm_modulation_params::lfo::LfoShapeChoice;
use mxm_params::ErasedParam;
use mxm_params::text;
use mxm_params::text::{StringToValue, ValueToString};
use mxm_preset::PresetIdentity;
use nice_plug::prelude::*;
use nice_plug::util::db_to_gain;
use std::sync::{Arc, RwLock};

/// Where the mix sits when the reverb is inserted: the brief's Init, **35 %**, not the delay's
/// half, because a reverb is set under its source more often than an echo is (the brief, §5; the
/// owner approved it with the brief, 2026-11-25).
pub const DEFAULT_MIX: f32 = 0.35;

pub use mxm_fx_bucket_verb_dsp::travel::{
    DRIVE_DB, MAX_DECAY_S, MAX_RATIO, MAX_SIZE_S, MIN_DECAY_S, MIN_RATIO, MIN_SIZE_S, RATE_HZ,
};

/// Size's Init, seconds: the video's 50 ms, P1's room. Its range is the DSP's (`travel`).
pub const DEFAULT_SIZE_S: f32 = 0.050;

/// Decay's Init, T60 in seconds (the brief, §5).
pub const DEFAULT_DECAY_S: f32 = 2.0;

/// Each line's Level in decibels, **Off at the bottom** (the brief, §5); its Init is 0 dB.
pub const LEVEL_DB: (f32, f32) = (-60.0, 6.0);

/// Wobble's Rate Init (the brief, §5).
pub const DEFAULT_RATE_HZ: f32 = 0.5;

/// The two LFOs' Rate, hertz (the brief, §12).
pub const LFO_RATE_HZ: (f32, f32) = (0.02, 20.0);
/// LFO 1's Init and LFO 2's, the second slower so the two do not move in step (the brief, §12).
pub const DEFAULT_LFO_HZ: [f32; 2] = [0.2, 0.13];

/// The tap motion's Rate, hertz, and its Init (the brief, §12).
pub const TAP_RATE_HZ: (f32, f32) = (0.05, 20.0);
/// See [`TAP_RATE_HZ`].
pub const DEFAULT_TAP_RATE_HZ: f32 = 1.0;

/// **Size's tempo sync** (the brief, §5; `plugin-conventions.md`, *Tempo sync is one button*):
/// 1/64 to 1/8 on the collection's one ladder, the top the longest, A's last tap on the division,
/// so Couple at zero is a tempo delay. Clamped to Size's own range ([`MxmFxBucketVerbParams::size_s`]).
pub const SIZE_SYNC: mxm_tempo::Ladder = mxm_tempo::Ladder::new(
    mxm_tempo::Span::new(
        mxm_tempo::Division::SixtyFourth,
        mxm_tempo::Division::Eighth,
    ),
    mxm_tempo::Direction::Time,
);

/// **Every LFO's tempo sync**: the LFO span, the top the fastest. Wobble's Rate, the two LFOs' and
/// the tap motion's (the brief, §12: synced on the LFO span as Wobble's Rate is), each clamped to its
/// own control's range.
pub const RATE_SYNC: mxm_tempo::Ladder =
    mxm_tempo::Ladder::new(mxm_tempo::Span::LFO, mxm_tempo::Direction::Rate);

/// Which part both lines fit: the delay's three single chips, **by stage count, never a maker's part
/// number** (the brief, §5). A mirror of the DSP's [`Line`], because `#[id]` and `#[name]` are this
/// plugin's public interface; the 8192-stage pair is two chips a line and is not offered (the
/// owner, 2026-11-25).
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipChoice {
    #[id = "1024"]
    #[name = "1024"]
    S1024,
    #[id = "3328"]
    #[name = "3328"]
    S3328,
    #[id = "4096"]
    #[name = "4096"]
    S4096,
}

impl ChipChoice {
    pub const ALL: [Self; 3] = [Self::S1024, Self::S3328, Self::S4096];

    pub const fn line(self) -> Line {
        match self {
            Self::S1024 => Line::S1024,
            Self::S3328 => Line::S3328,
            Self::S4096 => Line::S4096,
        }
    }
}

/// The chips' filters: following their clocks, or the 2 kHz of the reference echo circuits.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterChoice {
    #[id = "tracking"]
    #[name = "Tracking"]
    Tracking,
    #[id = "fixed"]
    #[name = "Fixed"]
    Fixed,
}

impl FilterChoice {
    pub const fn mode(self) -> FilterMode {
        match self {
            Self::Tracking => FilterMode::Tracking,
            Self::Fixed => FilterMode::Fixed,
        }
    }
}

/// Whether one cross return is inverted.
#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignChoice {
    #[id = "minus"]
    #[name = "Minus"]
    Minus,
    #[id = "plus"]
    #[name = "Plus"]
    Plus,
}

impl SignChoice {
    pub const fn sign(self) -> Sign {
        match self {
            Self::Minus => Sign::Minus,
            Self::Plus => Sign::Plus,
        }
    }
}

/// **A travel as nice-plug's range**: what every target's parameter is built on, so its range is
/// the one the room moves it along (`travel`).
pub fn range(travel: Travel) -> FloatRange {
    match travel {
        Travel::Linear { min, max } => FloatRange::Linear { min, max },
        Travel::Skewed { min, max, factor } => FloatRange::Skewed { min, max, factor },
    }
}

/// A log range: the power skew with the geometric mean at the middle (`Travel::log`).
fn log_range(min: f32, max: f32) -> FloatRange {
    range(Travel::log(min, max))
}

/// A linear gain whose decibels spread evenly across the travel, from `db.0` to `db.1`
/// (`Travel::gain`).
fn gain_range(db: (f32, f32)) -> FloatRange {
    range(Travel::gain(db))
}

/// A gain's decibels, rounded to the tenth its reading prints.
fn tenth_db(gain: f32) -> f32 {
    (20.0 * gain.max(f32::MIN_POSITIVE).log10() * 10.0).round() / 10.0
}

/// A tenth of a decibel, signed, `0.0 dB` at zero: printed from the rounded tenth, so the text is
/// the one the host's round trip reads back.
fn db_text(tenth: f32) -> String {
    if tenth == 0.0 {
        "0.0 dB".to_owned()
    } else {
        format!("{tenth:+.1} dB")
    }
}

/// Typed decibels back to a gain inside `db`: `-6`, `-6 dB`, `+3.0 dB`.
fn parse_db(text: &str, db: (f32, f32)) -> Option<f32> {
    let t = text.trim().to_ascii_lowercase();
    t.trim_end_matches("db")
        .trim()
        .parse::<f32>()
        .ok()
        .map(|v| db_to_gain(v.clamp(db.0, db.1)))
}

/// **Whether a line's Level is Off**: its reading rounds to the bottom of [`LEVEL_DB`].
pub fn level_is_off(gain: f32) -> bool {
    tenth_db(gain) <= LEVEL_DB.0
}

/// A line's Level as the room takes it: the gain, **zero at the bottom**, so Off is silent.
pub fn level_gain(gain: f32) -> f32 {
    if level_is_off(gain) { 0.0 } else { gain }
}

fn level(name: &'static str) -> FloatParam {
    FloatParam::new(name, 1.0, gain_range(LEVEL_DB))
        .with_value_to_string(Arc::new(|gain| {
            if level_is_off(gain) {
                "Off".to_owned()
            } else {
                db_text(tenth_db(gain))
            }
        }))
        .with_string_to_value(Arc::new(|text| {
            if text.trim().eq_ignore_ascii_case("off") {
                return Some(db_to_gain(LEVEL_DB.0));
            }
            parse_db(text, LEVEL_DB)
        }))
}

/// A line's place, `L100` to `R100`, `C` between: the brief's notation. The branch is the whole
/// percent the reading prints, never the raw value.
fn pan(name: &'static str, default: f32) -> FloatParam {
    FloatParam::new(
        name,
        default,
        FloatRange::Linear {
            min: -1.0,
            max: 1.0,
        },
    )
    .with_value_to_string(Arc::new(|v| {
        let percent = (v * 100.0).round();
        if percent == 0.0 {
            "C".to_owned()
        } else if percent < 0.0 {
            format!("L{:.0}", -percent)
        } else {
            format!("R{percent:.0}")
        }
    }))
    .with_string_to_value(Arc::new(|text| {
        let t = text.trim().to_ascii_lowercase();
        if matches!(t.as_str(), "c" | "centre" | "center") {
            return Some(0.0);
        }
        let (number, sign) = if let Some(rest) = t.strip_prefix('l') {
            (rest, -1.0)
        } else if let Some(rest) = t.strip_prefix('r') {
            (rest, 1.0)
        } else {
            (t.as_str(), 1.0)
        };
        number
            .trim()
            .trim_end_matches('%')
            .trim()
            .parse::<f32>()
            .ok()
            .map(|v| sign * v / 100.0)
    }))
}

/// A whole percent along `range`.
fn percent(name: impl Into<String>, default: f32, range: FloatRange) -> FloatParam {
    FloatParam::new(name, default, range)
        .with_value_to_string(text::percent())
        .with_string_to_value(text::parse_percent())
}

/// A whole percent from nought to one.
fn unit(name: impl Into<String>, default: f32) -> FloatParam {
    percent(name, default, FloatRange::Linear { min: 0.0, max: 1.0 })
}

/// Size in milliseconds: tenths below ten, whole from ten. **The branch is the tenths' reading**,
/// so 9.96 ms prints `10 ms` rather than `10.0 ms`, which would read back as `10 ms`.
fn v2s_size() -> ValueToString {
    Arc::new(|seconds| {
        let ms = seconds * 1_000.0;
        let fine = format!("{ms:.1}");
        if fine.parse::<f32>().is_ok_and(|v| v >= 10.0) {
            format!("{ms:.0} ms")
        } else {
            format!("{fine} ms")
        }
    })
}

/// Decay in seconds: hundredths below ten, tenths from ten, the branch the hundredths' reading.
fn v2s_seconds() -> ValueToString {
    Arc::new(|seconds| {
        let fine = format!("{seconds:.2}");
        if fine.parse::<f32>().is_ok_and(|v| v >= 10.0) {
            format!("{seconds:.1} s")
        } else {
            format!("{fine} s")
        }
    })
}

/// A typed time back to seconds: `2 s`, `2`, `500 ms`. A bare number is seconds, as Decay reads.
fn s2v_seconds() -> StringToValue {
    Arc::new(|text| {
        let t = text.trim().to_ascii_lowercase();
        if let Some(ms) = t.strip_suffix("ms") {
            ms.trim().parse::<f32>().ok().map(|v| v / 1_000.0)
        } else {
            t.trim_end_matches('s').trim().parse::<f32>().ok()
        }
    })
}

/// **Ratio prints `φ` at the golden ratio** (the brief's implementation notes): wherever its
/// three-decimal reading is φ's, so the mark and a typed `phi` land on the same text.
fn v2s_ratio() -> ValueToString {
    Arc::new(|ratio| {
        let reading = format!("{ratio:.3}");
        if reading == format!("{PHI:.3}") {
            "φ".to_owned()
        } else {
            reading
        }
    })
}

/// Typed `phi` or `φ` is the golden ratio; a fraction, `3/2`, is its quotient; a number is itself.
fn s2v_ratio() -> StringToValue {
    Arc::new(|text| {
        let t = text.trim().to_lowercase();
        if t == "phi" || t == "φ" {
            return Some(PHI as f32);
        }
        if let Some((over, under)) = t.split_once('/') {
            let (over, under) = (
                over.trim().parse::<f32>().ok()?,
                under.trim().parse::<f32>().ok()?,
            );
            return (under != 0.0).then(|| over / under);
        }
        t.trim_start_matches(['x', '×']).trim().parse::<f32>().ok()
    })
}

/// The chips' trimmer, as the delay reads its own: centre is the distortion minimum, `Trimmed`,
/// and each side a signed percent. The branch is the whole percent the reading prints.
fn v2s_bias() -> ValueToString {
    Arc::new(|v| {
        let percent = (v * 100.0).round();
        if percent == 0.0 {
            "Trimmed".to_owned()
        } else {
            format!("{percent:+.0} %")
        }
    })
}

fn s2v_bias() -> StringToValue {
    Arc::new(|text| {
        let t = text.trim();
        if t.eq_ignore_ascii_case("trimmed") {
            return Some(0.0);
        }
        t.trim_end_matches('%')
            .trim()
            .parse::<f32>()
            .ok()
            .map(|v| v / 100.0)
    })
}

/// Hertz: three decimals below one, two from one, the branch the three-decimal reading (the
/// delay's `v2s_hz`).
fn v2s_hz() -> ValueToString {
    Arc::new(|v| {
        if (v * 1000.0).round() >= 1000.0 {
            format!("{v:.2} Hz")
        } else {
            format!("{v:.3} Hz")
        }
    })
}

fn s2v_hz() -> StringToValue {
    Arc::new(|text| {
        let t = text.trim().to_ascii_lowercase();
        t.trim_end_matches("hz").trim().parse::<f32>().ok()
    })
}

/// A rate in hertz on a log range, read as Wobble's Rate reads.
fn hz(name: impl Into<String>, default: f32, range_hz: (f32, f32)) -> FloatParam {
    FloatParam::new(name, default, log_range(range_hz.0, range_hz.1))
        .with_value_to_string(v2s_hz())
        .with_string_to_value(s2v_hz())
}

/// **A rate in force**, hertz: the knob free, and synced the division its modulated position picks
/// on [`RATE_SYNC`], clamped to the knob's own range. With no tempo it is the knob again.
fn rate_in_force(rate: &FloatParam, sync: &BoolParam, tempo: Option<f64>) -> f32 {
    RATE_SYNC
        .resolve(
            sync.value(),
            tempo,
            rate.modulated_normalized_value(),
            f64::from(rate.preview_plain(0.0)),
            f64::from(rate.preview_plain(1.0)),
        )
        .map_or_else(|| rate.value(), |hz| hz as f32)
}

/// One LFO's three (the brief, §12): its Rate, its tempo sync and its Shape. **No depth**: each
/// route's amount is its depth, the collection's shared modulation. The shape's ids and names are
/// the kit's standard LFO's (`LfoShapeChoice`), as every plugin's LFO that copies no machine stores
/// them.
#[derive(Params)]
pub struct LfoParams {
    #[id = "rate"]
    pub rate: FloatParam,
    /// The Rate's tempo sync, the LFO span.
    #[id = "sync"]
    pub sync: BoolParam,
    #[id = "shape"]
    pub shape: EnumParam<LfoShapeChoice>,
}

impl LfoParams {
    /// LFO `n`, from one, at `rate_hz`, Sine, unsynced.
    fn new(n: usize, rate_hz: f32) -> Self {
        Self {
            rate: hz(format!("LFO {n} rate"), rate_hz, LFO_RATE_HZ),
            sync: BoolParam::new(format!("LFO {n} sync"), false),
            shape: EnumParam::new(format!("LFO {n} shape"), LfoShapeChoice::Sine),
        }
    }

    /// Its rate in force, hertz.
    pub fn rate_hz(&self, tempo: Option<f64>) -> f32 {
        rate_in_force(&self.rate, &self.sync, tempo)
    }
}

#[derive(Params)]
pub struct MxmFxBucketVerbParams {
    // The room.
    /// Line A's last tap's delay, and so the base clock; B follows at Ratio.
    #[id = "size"]
    pub size: FloatParam,
    /// Size's tempo sync: its position picks a division of the host's tempo.
    #[id = "size_sync"]
    pub size_sync: BoolParam,
    /// B's clock over A's.
    #[id = "ratio"]
    pub ratio: FloatParam,
    /// From two separate feedback delays (0) to the joined room (1).
    #[id = "couple"]
    pub couple: FloatParam,
    /// One cross return inverted, or not.
    #[id = "sign"]
    pub sign: EnumParam<SignChoice>,
    /// T60 at low and mid frequencies.
    #[id = "decay"]
    pub decay: FloatParam,
    /// The share of each line's input through its four chip allpasses (the brief, §13).
    #[id = "diffusion"]
    pub diffusion: FloatParam,
    /// The share of each line's feedback through its loop's chip allpass (the brief, §13).
    #[id = "density"]
    pub density: FloatParam,

    // The chip.
    /// Both lines' part.
    #[id = "chip"]
    pub chip: EnumParam<ChipChoice>,
    #[id = "filter"]
    pub filter: EnumParam<FilterChoice>,
    /// The chips' trimmer.
    #[id = "bias"]
    pub bias: FloatParam,
    /// Stretches both lines' tap constellations about their last taps.
    #[id = "spread"]
    pub spread: FloatParam,
    /// The input tilt, once, never in the loop.
    #[id = "tone"]
    pub tone: FloatParam,
    /// Level into the chips, the wet scaled back by the same.
    #[id = "drive"]
    pub drive: FloatParam,

    // Movement.
    #[id = "wobble"]
    pub wobble: FloatParam,
    #[id = "rate"]
    pub rate: FloatParam,
    /// Rate's tempo sync.
    #[id = "rate_sync"]
    pub rate_sync: BoolParam,
    /// The crossfade: the dry alone at nought (Off), the wet alone at one.
    #[id = "mix"]
    pub mix: FloatParam,

    // The individual delays: each line's six taps, to the output.
    #[id = "a_tap1"]
    pub a_tap1: FloatParam,
    #[id = "a_tap2"]
    pub a_tap2: FloatParam,
    #[id = "a_tap3"]
    pub a_tap3: FloatParam,
    #[id = "a_tap4"]
    pub a_tap4: FloatParam,
    #[id = "a_tap5"]
    pub a_tap5: FloatParam,
    #[id = "a_tap6"]
    pub a_tap6: FloatParam,
    #[id = "b_tap1"]
    pub b_tap1: FloatParam,
    #[id = "b_tap2"]
    pub b_tap2: FloatParam,
    #[id = "b_tap3"]
    pub b_tap3: FloatParam,
    #[id = "b_tap4"]
    pub b_tap4: FloatParam,
    #[id = "b_tap5"]
    pub b_tap5: FloatParam,
    #[id = "b_tap6"]
    pub b_tap6: FloatParam,

    // Each line in the wet.
    #[id = "a_level"]
    pub a_level: FloatParam,
    #[id = "b_level"]
    pub b_level: FloatParam,
    #[id = "a_pan"]
    pub a_pan: FloatParam,
    #[id = "b_pan"]
    pub b_pan: FloatParam,

    // The movement (the brief, §12): two LFOs, on the Movement card.
    #[nested(id_prefix = "lfo1", group = "LFO 1")]
    pub lfo1: LfoParams,
    #[nested(id_prefix = "lfo2", group = "LFO 2")]
    pub lfo2: LfoParams,

    // The tap motion, on the Lines card: one panel the twelve taps share, each tap its own value.
    /// How far each tap's level moves from its fader, up and down.
    #[id = "tap_motion"]
    pub tap_motion: FloatParam,
    /// How often each tap takes a new value.
    #[id = "tap_rate"]
    pub tap_rate: FloatParam,
    /// The tap motion Rate's tempo sync, the LFO span.
    #[id = "tap_sync"]
    pub tap_sync: BoolParam,
    /// From a step to each new value to a glide across the whole step.
    #[id = "tap_smooth"]
    pub tap_smooth: FloatParam,

    /// The routes from the two LFOs to the ten targets, `mod_<target>_<source>` and its presence.
    #[nested(group = "Modulation")]
    pub routes: crate::routes::Routes,

    /// Which preset is loaded, and what it looked like when it was.
    #[persist = "preset"]
    pub preset: RwLock<PresetIdentity>,
}

impl MxmFxBucketVerbParams {
    /// **Size in force**, seconds: the knob free, and synced the division its modulated position
    /// picks on [`SIZE_SYNC`], clamped to Size's own range. With no tempo it is the knob again. A
    /// division the chip cannot reach at this Ratio and host rate is clamped by the room, which
    /// stops the clock there (the brief, §5, Size).
    pub fn size_s(&self, tempo: Option<f64>) -> f64 {
        let size = &self.size;
        SIZE_SYNC
            .resolve(
                self.size_sync.value(),
                tempo,
                size.modulated_normalized_value(),
                f64::from(size.preview_plain(0.0)),
                f64::from(size.preview_plain(1.0)),
            )
            .unwrap_or_else(|| f64::from(size.value()))
    }

    /// **Wobble's rate in force**, hertz: the knob free, and synced the division its modulated
    /// position picks on [`RATE_SYNC`].
    pub fn rate_hz(&self, tempo: Option<f64>) -> f32 {
        rate_in_force(&self.rate, &self.rate_sync, tempo)
    }

    /// LFO 1 (`0`) or LFO 2 (`1`).
    pub fn lfo(&self, n: usize) -> &LfoParams {
        if n == 0 { &self.lfo1 } else { &self.lfo2 }
    }

    /// **The tap motion's rate in force**, hertz, its sync resolved as Wobble's is.
    pub fn tap_rate_hz(&self, tempo: Option<f64>) -> f32 {
        rate_in_force(&self.tap_rate, &self.tap_sync, tempo)
    }

    /// Line A's (`0`) or B's (`1`) six tap faders, first to last.
    pub fn taps(&self, line: usize) -> [&FloatParam; TAPS] {
        if line == 0 {
            [
                &self.a_tap1,
                &self.a_tap2,
                &self.a_tap3,
                &self.a_tap4,
                &self.a_tap5,
                &self.a_tap6,
            ]
        } else {
            [
                &self.b_tap1,
                &self.b_tap2,
                &self.b_tap3,
                &self.b_tap4,
                &self.b_tap5,
                &self.b_tap6,
            ]
        }
    }

    /// **Every parameter with its permanent id, in declaration order**: what a preset writes and
    /// Init restores (`mxm_preset::Instrument::parameters`), the panel's controls then the routes.
    /// `every_parameter_is_listed_once_in_declaration_order` holds it to the struct.
    pub fn all_parameters(&self) -> Vec<(&'static str, &dyn ErasedParam)> {
        let mut all = self.controls();
        all.extend(self.routes.parameters());
        all
    }

    /// **The panel's controls**, every parameter but the routes, in declaration order: what the
    /// editor binds to a control of its own. The routes are drawn by the shared stack under the
    /// control each moves (`crate::routes`).
    pub fn controls(&self) -> Vec<(&'static str, &dyn ErasedParam)> {
        vec![
            ("size", &self.size),
            ("size_sync", &self.size_sync),
            ("ratio", &self.ratio),
            ("couple", &self.couple),
            ("sign", &self.sign),
            ("decay", &self.decay),
            ("diffusion", &self.diffusion),
            ("density", &self.density),
            ("chip", &self.chip),
            ("filter", &self.filter),
            ("bias", &self.bias),
            ("spread", &self.spread),
            ("tone", &self.tone),
            ("drive", &self.drive),
            ("wobble", &self.wobble),
            ("rate", &self.rate),
            ("rate_sync", &self.rate_sync),
            ("mix", &self.mix),
            ("a_tap1", &self.a_tap1),
            ("a_tap2", &self.a_tap2),
            ("a_tap3", &self.a_tap3),
            ("a_tap4", &self.a_tap4),
            ("a_tap5", &self.a_tap5),
            ("a_tap6", &self.a_tap6),
            ("b_tap1", &self.b_tap1),
            ("b_tap2", &self.b_tap2),
            ("b_tap3", &self.b_tap3),
            ("b_tap4", &self.b_tap4),
            ("b_tap5", &self.b_tap5),
            ("b_tap6", &self.b_tap6),
            ("a_level", &self.a_level),
            ("b_level", &self.b_level),
            ("a_pan", &self.a_pan),
            ("b_pan", &self.b_pan),
            ("lfo1_rate", &self.lfo1.rate),
            ("lfo1_sync", &self.lfo1.sync),
            ("lfo1_shape", &self.lfo1.shape),
            ("lfo2_rate", &self.lfo2.rate),
            ("lfo2_sync", &self.lfo2.sync),
            ("lfo2_shape", &self.lfo2.shape),
            ("tap_motion", &self.tap_motion),
            ("tap_rate", &self.tap_rate),
            ("tap_sync", &self.tap_sync),
            ("tap_smooth", &self.tap_smooth),
        ]
    }

    /// **The parameters the movement added** (the brief, §12), by permanent id: the LFOs', the tap
    /// motion's and every route's, Diffusion's and Density's among them.
    pub fn is_movement(id: &str) -> bool {
        MOVEMENT_CONTROLS.contains(&id) || crate::routes::route_of(id).is_some()
    }

    /// **Every parameter added after the room's thirty-two**: the movement (§12) and Diffusion and
    /// Density (§13), by permanent id. What an older preset or project does not name, and loads at
    /// its default, still and dry of the diffusers (`preset::add_later_off`,
    /// `Instrument::default_missing_legacy_parameter`).
    pub fn is_later(id: &str) -> bool {
        Self::is_movement(id) || DIFFUSION_CONTROLS.contains(&id)
    }
}

/// §13's two controls; their routes are the movement's.
pub const DIFFUSION_CONTROLS: [&str; 2] = ["diffusion", "density"];

/// The movement's own controls, the LFOs' and the tap motion's: with the routes, what §12 added.
pub const MOVEMENT_CONTROLS: [&str; 10] = [
    "lfo1_rate",
    "lfo1_sync",
    "lfo1_shape",
    "lfo2_rate",
    "lfo2_sync",
    "lfo2_shape",
    "tap_motion",
    "tap_rate",
    "tap_sync",
    "tap_smooth",
];

impl Default for MxmFxBucketVerbParams {
    /// **Init is the brief's** (*Init*): the room P1 heard. Chip 3328, Size 50 ms, Ratio φ, Couple
    /// 100 %, Sign Minus, Decay 2 s, Tracking, Bias 0, Spread 100 %, Tone 0, Drive 0 dB, Wobble 0 at
    /// 0.5 Hz, each line's tap 6 alone at 100 %, Levels 0 dB, A left and B right, Mix 35 %; the LFOs
    /// at 0.2 and 0.13 Hz, Sine, **no route present and Motion at zero** (§12), so Init is still
    /// the room P1 heard.
    fn default() -> Self {
        let tap = |line: char, index: usize| {
            unit(
                format!("{} tap {}", line.to_ascii_uppercase(), index + 1),
                if index == TAPS - 1 { 1.0 } else { 0.0 },
            )
        };
        let travel_of = |t: usize| range(travel::of(t));
        Self {
            size: FloatParam::new("Size", DEFAULT_SIZE_S, travel_of(target::SIZE))
                .with_value_to_string(v2s_size())
                .with_string_to_value(text::parse_time()),
            size_sync: BoolParam::new("Size sync", false),
            ratio: FloatParam::new("Ratio", PHI as f32, travel_of(target::RATIO))
                .with_value_to_string(v2s_ratio())
                .with_string_to_value(s2v_ratio()),
            couple: percent("Couple", 1.0, travel_of(target::COUPLE)),
            sign: EnumParam::new("Sign", SignChoice::Minus),
            decay: FloatParam::new("Decay", DEFAULT_DECAY_S, travel_of(target::DECAY))
                .with_value_to_string(v2s_seconds())
                .with_string_to_value(s2v_seconds()),
            diffusion: percent("Diffusion", 0.0, travel_of(target::DIFFUSION)),
            density: percent("Density", 0.0, travel_of(target::DENSITY)),

            chip: EnumParam::new("Chip", ChipChoice::S3328),
            filter: EnumParam::new("Filter", FilterChoice::Tracking),
            bias: FloatParam::new("Bias", 0.0, travel_of(target::BIAS))
                .with_value_to_string(v2s_bias())
                .with_string_to_value(s2v_bias()),
            spread: percent("Spread", 1.0, FloatRange::Linear { min: 0.0, max: 2.0 }),
            tone: percent("Tone", 0.0, travel_of(target::TONE)),
            drive: FloatParam::new("Drive", 1.0, travel_of(target::DRIVE))
                .with_value_to_string(Arc::new(|gain| db_text(tenth_db(gain))))
                .with_string_to_value(Arc::new(|text| parse_db(text, DRIVE_DB))),

            wobble: percent("Wobble", 0.0, travel_of(target::WOBBLE)),
            rate: FloatParam::new("Rate", DEFAULT_RATE_HZ, travel_of(target::RATE))
                .with_value_to_string(v2s_hz())
                .with_string_to_value(s2v_hz()),
            rate_sync: BoolParam::new("Rate sync", false),
            mix: percent("Mix", DEFAULT_MIX, travel_of(target::MIX)),

            a_tap1: tap('a', 0),
            a_tap2: tap('a', 1),
            a_tap3: tap('a', 2),
            a_tap4: tap('a', 3),
            a_tap5: tap('a', 4),
            a_tap6: tap('a', 5),
            b_tap1: tap('b', 0),
            b_tap2: tap('b', 1),
            b_tap3: tap('b', 2),
            b_tap4: tap('b', 3),
            b_tap5: tap('b', 4),
            b_tap6: tap('b', 5),

            a_level: level("A level"),
            b_level: level("B level"),
            a_pan: pan("A pan", -1.0),
            b_pan: pan("B pan", 1.0),

            lfo1: LfoParams::new(1, DEFAULT_LFO_HZ[0]),
            lfo2: LfoParams::new(2, DEFAULT_LFO_HZ[1]),

            tap_motion: unit("Tap motion", 0.0),
            tap_rate: hz("Tap rate", DEFAULT_TAP_RATE_HZ, TAP_RATE_HZ),
            tap_sync: BoolParam::new("Tap rate sync", false),
            tap_smooth: unit("Tap smooth", 0.0),

            routes: crate::routes::Routes::new(),

            preset: RwLock::new(PresetIdentity::none()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Thirty-two parameters in the room, Diffusion and Density beside them, and fifty-eight for
    /// its movement** (the brief, §2, §5, §12 and §13): the LFOs' six, the tap motion's four and
    /// forty-eight routes. Every one of the sixty added after the room's thirty-two is later
    /// (`is_later`), so an older file loads it at its default.
    #[test]
    fn there_are_thirty_two_in_the_room_and_sixty_added_after_them() {
        let params = MxmFxBucketVerbParams::default();
        let ids: Vec<String> = params.param_map().into_iter().map(|(id, ..)| id).collect();
        assert_eq!(
            ids.len(),
            92,
            "the inventory moved: {} parameters",
            ids.len()
        );
        let movement = ids
            .iter()
            .filter(|id| MxmFxBucketVerbParams::is_movement(id))
            .count();
        assert_eq!(movement, 58);
        assert_eq!(ids.iter().filter(|id| id.starts_with("mod_")).count(), 48);
        let later = ids
            .iter()
            .filter(|id| MxmFxBucketVerbParams::is_later(id))
            .count();
        assert_eq!(later, 60);
        // Diffusion and Density sit beside Decay, on the Room card, and are §13's.
        let decay = ids.iter().position(|id| id == "decay").unwrap();
        assert_eq!(ids[decay + 1..decay + 3], ["diffusion", "density"]);
    }

    /// **Every parameter is listed once, in declaration order**, or it falls silently out of every
    /// preset and out of Init.
    #[test]
    fn every_parameter_is_listed_once_in_declaration_order() {
        let params = MxmFxBucketVerbParams::default();
        let declared: Vec<String> = params.param_map().into_iter().map(|(id, ..)| id).collect();
        let listed: Vec<&str> = params.all_parameters().iter().map(|(id, _)| *id).collect();
        assert_eq!(listed, declared);
    }

    /// Each mirror covers its DSP type: Chip the delay's three single parts and never the pair.
    #[test]
    fn every_mirror_covers_its_dsp_type() {
        let lines: Vec<Line> = ChipChoice::ALL.iter().map(|c| c.line()).collect();
        assert_eq!(lines, [Line::S1024, Line::S3328, Line::S4096]);
        assert!(
            !lines.contains(&Line::S8192),
            "the pair is two chips a line"
        );
        assert_eq!(FilterChoice::Tracking.mode(), FilterMode::Tracking);
        assert_eq!(FilterChoice::Fixed.mode(), FilterMode::Fixed);
        assert_eq!(SignChoice::Minus.sign(), Sign::Minus);
        assert_eq!(SignChoice::Plus.sign(), Sign::Plus);
    }

    /// **Init is the brief's**, parameter by parameter (the brief, *Init*).
    #[test]
    fn init_is_the_brief() {
        let p = MxmFxBucketVerbParams::default();
        assert_eq!(p.chip.value(), ChipChoice::S3328);
        assert_eq!(p.size.value(), 0.050);
        assert!(!p.size_sync.value());
        assert_eq!(p.ratio.value(), PHI as f32);
        assert_eq!(p.couple.value(), 1.0);
        assert_eq!(p.sign.value(), SignChoice::Minus);
        assert_eq!(p.decay.value(), 2.0);
        assert_eq!(p.filter.value(), FilterChoice::Tracking);
        assert_eq!(p.bias.value(), 0.0);
        assert_eq!(p.spread.value(), 1.0);
        assert_eq!(p.tone.value(), 0.0);
        assert_eq!(p.drive.value(), 1.0, "Drive 0 dB");
        assert_eq!(p.wobble.value(), 0.0);
        assert_eq!(p.rate.value(), 0.5);
        assert!(!p.rate_sync.value());
        assert_eq!(p.mix.value(), 0.35, "Mix 35 %");
        for line in 0..2 {
            let taps: Vec<f32> = p.taps(line).iter().map(|t| t.value()).collect();
            assert_eq!(taps, [0.0, 0.0, 0.0, 0.0, 0.0, 1.0], "tap 6 alone");
        }
        assert_eq!(p.a_level.value(), 1.0, "0 dB");
        assert_eq!(p.b_level.value(), 1.0, "0 dB");
        assert_eq!(p.a_pan.value(), -1.0, "A left");
        assert_eq!(p.b_pan.value(), 1.0, "B right");
        // And as the host reads them.
        let text = |param: &dyn ErasedParam| param.format(param.normalised());
        assert_eq!(text(&p.size), "50 ms");
        assert_eq!(text(&p.ratio), "φ");
        assert_eq!(text(&p.decay), "2.00 s");
        assert_eq!(text(&p.drive), "0.0 dB");
        assert_eq!(text(&p.a_level), "0.0 dB");
        assert_eq!(text(&p.a_pan), "L100");
        assert_eq!(text(&p.b_pan), "R100");
        assert_eq!(text(&p.bias), "Trimmed");
        assert_eq!(text(&p.mix), "35 %");
        // The movement (§12): the LFOs at 0.2 and 0.13 Hz, Sine, free; the taps still at 1 Hz,
        // Smooth 0; no route present, every amount at zero.
        for (n, hz) in [(0, 0.2), (1, 0.13)] {
            assert_eq!(p.lfo(n).rate.value(), hz);
            assert!(!p.lfo(n).sync.value());
            assert_eq!(p.lfo(n).shape.value(), LfoShapeChoice::Sine);
        }
        assert_eq!(p.tap_motion.value(), 0.0);
        assert_eq!(p.tap_rate.value(), 1.0);
        assert!(!p.tap_sync.value());
        assert_eq!(p.tap_smooth.value(), 0.0);
        for group in p.routes.each() {
            for source in 0..2 {
                assert!(!group.presence_param(source).value());
                assert_eq!(group.amount_param(source).value(), 0.0);
            }
        }
        assert_eq!(text(&p.lfo1.rate), "0.200 Hz");
        assert_eq!(text(&p.lfo2.rate), "0.130 Hz");
        assert_eq!(text(&p.lfo1.shape), "Sine");
        assert_eq!(text(&p.tap_rate), "1.00 Hz");
    }

    /// **The twelve targets' ranges are the DSP's travels, to the bit**, and the travels' arithmetic
    /// is nice-plug's: a stored normalised value means the same to the knob and to the room's
    /// routes. The gain skew and the decibels checked against nice-plug's own helpers.
    #[test]
    fn the_travels_are_the_parameters_ranges() {
        use mxm_fx_bucket_verb_dsp::routing::TARGETS;
        let p = MxmFxBucketVerbParams::default();
        let params: [&FloatParam; TARGETS] = [
            &p.size,
            &p.ratio,
            &p.couple,
            &p.decay,
            &p.diffusion,
            &p.density,
            &p.bias,
            &p.drive,
            &p.tone,
            &p.wobble,
            &p.rate,
            &p.mix,
        ];
        for (t, param) in params.into_iter().enumerate() {
            let travel = travel::of(t);
            let range = range(travel);
            for step in 0..=200 {
                let n = step as f32 / 200.0;
                let plain = range.unnormalize(n);
                assert_eq!(
                    travel.unnormalize(n).to_bits(),
                    plain.to_bits(),
                    "{t} at {n}"
                );
                assert_eq!(
                    travel.normalize(plain).to_bits(),
                    range.normalize(plain).to_bits(),
                    "{t} at {plain}"
                );
                assert_eq!(param.preview_plain(n).to_bits(), plain.to_bits());
            }
        }
        let FloatRange::Skewed { min, max, factor } = range(Travel::gain(DRIVE_DB)) else {
            panic!("Drive is a gain skew");
        };
        assert_eq!(min.to_bits(), db_to_gain(DRIVE_DB.0).to_bits());
        assert_eq!(max.to_bits(), db_to_gain(DRIVE_DB.1).to_bits());
        assert_eq!(
            factor.to_bits(),
            FloatRange::gain_skew_factor(DRIVE_DB.0, DRIVE_DB.1).to_bits()
        );
        for db in [-100.5, -100.0, -60.0, -12.0, 0.0, 3.3, 18.0] {
            assert_eq!(travel::db_to_gain(db).to_bits(), db_to_gain(db).to_bits());
        }
    }

    /// The ranges are the brief's, read at the ends of each travel.
    #[test]
    fn the_ranges_are_the_briefs() {
        let p = MxmFxBucketVerbParams::default();
        let ends = |param: &FloatParam| (param.preview_plain(0.0), param.preview_plain(1.0));
        let near = |(a, b): (f32, f32), (x, y): (f32, f32)| {
            assert!((a - x).abs() < 1e-4 * x.abs().max(1.0), "{a} against {x}");
            assert!((b - y).abs() < 1e-4 * y.abs().max(1.0), "{b} against {y}");
        };
        near(ends(&p.size), (0.005, 0.25));
        near(ends(&p.ratio), (0.25, 4.0));
        near(ends(&p.couple), (0.0, 1.0));
        near(ends(&p.decay), (0.2, 20.0));
        near(ends(&p.bias), (-1.0, 1.0));
        near(ends(&p.spread), (0.0, 2.0));
        near(ends(&p.tone), (-1.0, 1.0));
        near(ends(&p.drive), (db_to_gain(-12.0), db_to_gain(18.0)));
        near(ends(&p.wobble), (0.0, 1.0));
        near(ends(&p.rate), (0.05, 8.0));
        near(ends(&p.mix), (0.0, 1.0));
        near(ends(&p.a_level), (db_to_gain(-60.0), db_to_gain(6.0)));
        near(ends(&p.a_pan), (-1.0, 1.0));
        near(ends(&p.lfo1.rate), (0.02, 20.0));
        near(ends(&p.lfo2.rate), (0.02, 20.0));
        near(ends(&p.tap_motion), (0.0, 1.0));
        near(ends(&p.tap_rate), (0.05, 20.0));
        near(ends(&p.tap_smooth), (0.0, 1.0));
        for group in p.routes.each() {
            near(ends(group.amount_param(0)), (-1.0, 1.0));
            near(ends(group.amount_param(1)), (-1.0, 1.0));
        }
        // The log ranges put their geometric mean at the middle: Decay's 2 s, Ratio's unity.
        assert!((p.decay.preview_plain(0.5) - 2.0).abs() < 1e-4);
        assert!((p.ratio.preview_plain(0.5) - 1.0).abs() < 1e-4);
        // Level is Off at the bottom, and the room hears it as silence.
        assert_eq!(p.a_level.format(0.0), "Off");
        assert_eq!(level_gain(p.a_level.preview_plain(0.0)), 0.0);
        assert_eq!(level_gain(1.0), 1.0);
    }

    /// **Ratio's text prints `φ` at the golden ratio and parses `phi` and `φ`** (the brief's
    /// implementation notes), and reads its other marks.
    #[test]
    fn ratio_reads_and_takes_the_golden_ratio() {
        let p = MxmFxBucketVerbParams::default();
        for typed in ["phi", "PHI", "φ", "Φ", " phi "] {
            let n = p.ratio.parse(typed).unwrap_or_else(|| panic!("{typed:?}"));
            assert!(
                (p.ratio.preview_plain(n) - PHI as f32).abs() < 1e-5,
                "{typed:?}"
            );
            assert_eq!(p.ratio.format(n), "φ", "{typed:?}");
        }
        let at = |typed: &str| p.ratio.preview_plain(p.ratio.parse(typed).unwrap());
        assert!((at("3/2") - 1.5).abs() < 1e-5);
        assert!((at("2") - 2.0).abs() < 1e-5);
        assert!((at("1") - 1.0).abs() < 1e-5);
        assert_eq!(p.ratio.format(p.ratio.parse("3/2").unwrap()), "1.500");
        assert_eq!(p.ratio.format(p.ratio.parse("1.600").unwrap()), "1.600");
    }

    /// **Size sync picks a division from 1/64 to 1/8**, the top the longest, and is the knob with
    /// no tempo; Rate sync picks one on the LFO ladder, the top the fastest.
    #[test]
    fn the_syncs_pick_their_divisions_and_are_the_knob_without_a_tempo() {
        use mxm_tempo::Division;
        let p = MxmFxBucketVerbParams::default();
        let set = |param: &FloatParam, normalized: f32| unsafe {
            use nice_plug::params::InternalParamMut;
            let _ = param._internal_set_normalized_value(normalized);
        };
        let sync = |param: &BoolParam| unsafe {
            use nice_plug::params::InternalParamMut;
            let _ = param._internal_set_normalized_value(1.0);
        };
        assert_eq!(p.size_s(Some(120.0)), 0.05f32 as f64, "off is the knob");
        sync(&p.size_sync);
        assert_eq!(p.size_s(None), 0.05f32 as f64, "no tempo is the knob");
        set(&p.size, 0.0);
        assert!((p.size_s(Some(120.0)) - Division::SixtyFourth.seconds(120.0)).abs() < 1e-9);
        set(&p.size, 1.0);
        assert!((p.size_s(Some(120.0)) - Division::Eighth.seconds(120.0)).abs() < 1e-9);
        // Clamped to Size's own range: an eighth at 40 bpm is 750 ms.
        assert!((p.size_s(Some(40.0)) - f64::from(MAX_SIZE_S)).abs() < 1e-6);

        assert_eq!(p.rate_hz(Some(120.0)), 0.5, "off is the knob");
        sync(&p.rate_sync);
        set(&p.rate, 1.0);
        let top = p.rate_hz(Some(120.0));
        set(&p.rate, 0.0);
        let bottom = p.rate_hz(Some(120.0));
        assert!((top - Division::ThirtySecond.hz(120.0).clamp(0.05, 8.0) as f32).abs() < 1e-4);
        assert!((bottom - Division::FourBars.hz(120.0) as f32).abs() < 1e-4);
    }

    /// **The LFOs' and the tap motion's Rates sync on the LFO span**, as Wobble's does: the top
    /// the fastest division, the bottom the slowest, each held to its own range, and the knob
    /// without a tempo.
    #[test]
    fn the_lfos_and_the_tap_motion_sync_on_the_lfo_span() {
        use mxm_tempo::Division;
        use nice_plug::params::InternalParamMut;
        let p = MxmFxBucketVerbParams::default();
        fn set(param: &impl InternalParamMut, n: f32) {
            unsafe {
                let _ = param._internal_set_normalized_value(n);
            }
        }
        assert_eq!(p.lfo(0).rate_hz(Some(120.0)), 0.2, "off is the knob");
        assert_eq!(p.tap_rate_hz(Some(120.0)), 1.0, "off is the knob");
        let read = |which: usize, tempo| match which {
            0 => p.lfo(0).rate_hz(tempo),
            1 => p.lfo(1).rate_hz(tempo),
            _ => p.tap_rate_hz(tempo),
        };
        for (which, (sync, rate)) in [
            (&p.lfo1.sync, &p.lfo1.rate),
            (&p.lfo2.sync, &p.lfo2.rate),
            (&p.tap_sync, &p.tap_rate),
        ]
        .into_iter()
        .enumerate()
        {
            set(sync, 1.0);
            set(rate, 1.0);
            let top = read(which, Some(120.0));
            assert!(
                (top - Division::ThirtySecond.hz(120.0) as f32).abs() < 1e-3,
                "{top}"
            );
            set(rate, 0.0);
            let bottom = read(which, Some(120.0));
            assert!(
                (bottom - Division::FourBars.hz(120.0) as f32).abs() < 1e-4,
                "{bottom}"
            );
            assert_eq!(read(which, None), rate.value(), "no tempo is the knob");
        }
    }

    /// Plain values either side of a formatter's branch point: the point, and fractions of the
    /// **finer** branch's printed step around it, both halves of its rounding included.
    fn around(point: f32, step: f32) -> impl Iterator<Item = f32> {
        [
            -1.0, -0.6, -0.5, -0.49, -0.4, -0.1, 0.0, 0.1, 0.4, 0.49, 0.5, 0.6, 1.0,
        ]
        .into_iter()
        .map(move |k| point + k * step)
    }

    /// Every place a formatter here changes its unit, its precision or its words, in plain units,
    /// with the finer branch's printed step.
    fn branch_points(id: &str) -> Vec<(f32, f32)> {
        match id {
            // `v2s_size`: tenths of a millisecond below ten, whole from ten.
            "size" => vec![(0.00995, 0.000_1), (0.010, 0.000_1)],
            // `v2s_seconds`: hundredths below ten seconds, tenths from ten.
            "decay" => vec![(9.995, 0.01), (10.0, 0.01)],
            // `v2s_ratio`: φ where the three-decimal reading is φ's.
            "ratio" => vec![(1.6175, 0.001), (1.6185, 0.001)],
            // `v2s_hz`: three decimals below a hertz, two from one.
            "rate" | "lfo1_rate" | "lfo2_rate" | "tap_rate" => vec![(1.0, 0.001)],
            // A route's whole percent, either side of its zero.
            id if crate::routes::route_of(id).is_some_and(|(.., presence)| !presence) => {
                vec![(-0.005, 0.0001), (0.005, 0.0001)]
            }
            // `v2s_bias` and the pans: their words where the whole percent rounds to zero.
            "bias" | "a_pan" | "b_pan" => vec![(-0.005, 0.0001), (0.005, 0.0001)],
            // The levels: Off where the tenth of a decibel rounds to the bottom.
            "a_level" | "b_level" => vec![(db_to_gain(-59.95), 0.000_001)],
            _ => Vec::new(),
        }
    }

    /// **Every parameter's text survives the host's round trip**, with the unit on, across the
    /// collection's grids and switch points (`mxm_plugin_test::text_checks`), plus both sides of
    /// every branch point in [`branch_points`].
    #[test]
    fn every_parameter_text_survives_the_hosts_round_trip() {
        let params = MxmFxBucketVerbParams::default();
        let boundaries: Vec<f32> = params
            .param_map()
            .iter()
            .flat_map(|(id, _, _)| branch_points(id))
            .flat_map(|(point, step)| around(point, step))
            .collect();
        mxm_plugin_test::text_checks::every_text_round_trips(&params, &boundaries);
    }
}
