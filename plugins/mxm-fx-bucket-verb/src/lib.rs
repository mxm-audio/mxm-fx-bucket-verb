//! mxm-fx-bucket-verb: an experimental stereo reverb made of two bucket brigade lines.
//!
//! The room is `crates/mxm-fx-bucket-verb-dsp`: two of mxm-bucket-delay's lines at a locked clock
//! ratio, each with its six taps, joined through a rotation from two corridors to one room. This
//! crate is the thin CLAP and VST3 shell over it: the brief's thirty-two parameters
//! (`docs/briefs/mxm-fx-bucket-verb.md`, §5) and §12's fifty for the movement (two LFOs and their
//! routes, `routes`, and the tap motion), the two layouts, the activity contract reported to the
//! host, presets, the telemetry and the editor (`editor`, the brief's four cards and its room
//! display). Not affiliated with or endorsed by Panasonic or Erica Synths.
//!
//! # The room does the work, the shell passes targets
//!
//! Each block resolves the tempo syncs, hands the room its `Shape` (Chip and Filter) and its
//! `Controls`, and runs it a sample at a time. The room smooths every control and glides the clock
//! itself, fades the wet around a Chip or Filter change, and decides when it is doing nothing:
//! **Off** at Mix zero (the dry to the bit, the lines emptied), **Idle** once a tail has parked on
//! its calibrated snap. The shell reports `Normal` whenever the room is quiet and `Tail` with the
//! room's own count, from now, while it rings.
//!
//! # Two layouts
//!
//! One in, two out feeds both lines from the one input and copies its dry to both outputs; two in,
//! two out feeds the left into line A and the right into line B. **Never summed**: summing would
//! silence anti-correlated material.

/// The plugin's name, and the **only** place it is written in this crate.
///
/// A macro rather than a `const` because [`CLAP_ID`] is built with `concat!`, which takes literals.
macro_rules! plugin_name {
    () => {
        "mxm-fx-bucket-verb"
    };
}

/// What the host displays.
pub const NAME: &str = plugin_name!();

/// The permanent CLAP identifier (the owner's R1, 2026-11-25).
///
/// **Assembled from [`plugin_name!`], never from `CARGO_PKG_NAME`**: a `git mv` of this directory
/// must not silently change the plugin's permanent identity and orphan every preset and project
/// written under it.
pub const CLAP_ID: &str = concat!("dk.mxm.", plugin_name!());

/// The rate the room is built at before a host activates the plugin, and what the editor's display
/// assumes until one has (`telemetry::Telemetry::sample_rate`).
pub const DEFAULT_SAMPLE_RATE: f32 = 48_000.0;

pub mod editor;
pub mod params;
pub mod preset;
pub mod routes;
pub mod telemetry;

use mxm_fx_bucket_verb_dsp::{Controls, LfoControls, Room, Shape, TAPS, TapMotion};
use nice_plug::prelude::*;
use params::MxmFxBucketVerbParams;
use std::sync::Arc;
use telemetry::Telemetry;

pub struct MxmFxBucketVerb {
    pub params: Arc<MxmFxBucketVerbParams>,
    /// The only channel to the editor.
    telemetry: Arc<Telemetry>,
    room: Room,
    sample_rate: f32,
    /// Input channels in the negotiated layout: one or two.
    input_channels: usize,
}

impl Default for MxmFxBucketVerb {
    fn default() -> Self {
        let params = Arc::new(MxmFxBucketVerbParams::default());
        let room = Room::new(
            DEFAULT_SAMPLE_RATE,
            shape_of(&params),
            &controls_of(&params, None),
        );
        Self {
            params,
            telemetry: Telemetry::shared(),
            room,
            sample_rate: DEFAULT_SAMPLE_RATE,
            input_channels: 1,
        }
    }
}

/// The structural settings as the parameters stand: a change fades through the room.
fn shape_of(p: &MxmFxBucketVerbParams) -> Shape {
    Shape {
        chip: p.chip.value().line(),
        filter: p.filter.value().mode(),
    }
}

/// The room's targets as the parameters and the tempo stand. **Plain values, unsmoothed**: the
/// room smooths and glides them itself.
fn controls_of(p: &MxmFxBucketVerbParams, tempo: Option<f64>) -> Controls {
    let taps = |line: usize| -> [f32; TAPS] { p.taps(line).map(|tap| tap.value()) };
    Controls {
        size_s: p.size_s(tempo),
        ratio: f64::from(p.ratio.value()),
        couple: f64::from(p.couple.value()),
        sign: p.sign.value().sign(),
        decay_s: f64::from(p.decay.value()),
        spread: p.spread.value(),
        bias: p.bias.value(),
        tone: p.tone.value(),
        drive: p.drive.value(),
        mix: p.mix.value(),
        diffusion: p.diffusion.value(),
        density: p.density.value(),
        wobble: p.wobble.value(),
        wobble_rate_hz: p.rate_hz(tempo),
        taps: [taps(0), taps(1)],
        level: [
            params::level_gain(p.a_level.value()),
            params::level_gain(p.b_level.value()),
        ],
        pan: [p.a_pan.value(), p.b_pan.value()],
        lfo: [0, 1].map(|n| LfoControls {
            rate_hz: p.lfo(n).rate_hz(tempo),
            shape: p.lfo(n).shape.value().into(),
        }),
        routing: p.routes.routing(),
        motion: TapMotion {
            depth: p.tap_motion.value(),
            rate_hz: p.tap_rate_hz(tempo),
            smooth: p.tap_smooth.value(),
        },
    }
}

impl MxmFxBucketVerb {
    /// What `activate` does, and what a test does in its place.
    fn prepare(&mut self, sample_rate: f32, input_channels: usize) {
        // Forget the last activation's tempo: nice-plug resets right after activating, and a
        // division resolved from a tempo the host may since have changed would seed the room.
        self.telemetry.publish_tempo(None);
        // The display draws the delays in force, which the host's rate clamps at small Sizes.
        self.telemetry.publish_sample_rate(sample_rate);
        self.sample_rate = sample_rate;
        self.input_channels = input_channels;
        // Allocates both lines (each `Bbd` its longest). Here, never in `process`.
        self.room = Room::new(sample_rate, self.shape(), &self.controls(None));
        self.settle();
    }

    /// Lands every control at its target and empties the room, as a reset or a fresh activation
    /// must: the syncs re-resolved from the parameters as they stand and the last tempo seen, so
    /// nothing is seeded from a previous division.
    fn settle(&mut self) {
        let tempo = self.telemetry.tempo();
        self.room.set_shape(self.shape());
        self.room.set_controls(&self.controls(tempo));
        self.room.reset();
    }

    fn shape(&self) -> Shape {
        shape_of(&self.params)
    }

    fn controls(&self, tempo: Option<f64>) -> Controls {
        controls_of(&self.params, tempo)
    }

    /// What `activate` does, reachable from an integration test that has no host.
    pub fn prepare_for_test(&mut self, sample_rate: f32, input_channels: usize) {
        self.prepare(sample_rate, input_channels);
    }

    /// The room, for a test's or an example's own hooks (the noiseless twin through
    /// `Room::lines_mut` and `Room::diffusers_mut`). Never called by the plugin itself.
    #[doc(hidden)]
    pub fn room_for_test(&mut self) -> &mut Room {
        &mut self.room
    }

    /// One block, reachable from an integration test. The same entry `process` uses.
    pub fn process_block_for_test(
        &mut self,
        channels: &mut [&mut [f32]],
        tempo: Option<f64>,
    ) -> ProcessStatus {
        self.process_block(channels, tempo)
    }

    fn process_block(&mut self, channels: &mut [&mut [f32]], tempo: Option<f64>) -> ProcessStatus {
        let Some(first) = channels.first() else {
            return ProcessStatus::Normal;
        };
        let n = first.len();
        let one_input = self.input_channels < 2 || channels.len() < 2;

        // Before anything else: the panel names the division a synced Size or Rate selects.
        self.telemetry.publish_tempo(tempo);

        // Targets, once a block: the room smooths, glides and fades toward them.
        let controls = self.controls(tempo);
        self.room.set_shape(self.shape());
        self.room.set_controls(&controls);

        // **The wet, against the dry the crossfade left**: `out − (1 − Mix)·dry`. Mix is the
        // target, so while the room's own Mix smoother is moving the ring is off by that much;
        // it is a display's brightness, and the dry it weighs is the exact one.
        let dry_gain = 1.0 - controls.mix.clamp(0.0, 1.0);
        let finite = |x: f32| if x.is_finite() { x } else { 0.0 };
        let mut peak = 0.0f32;
        let mut ring = 0.0f32;
        for i in 0..n {
            let in_l = channels[0][i];
            let in_r = if one_input { in_l } else { channels[1][i] };
            let (out_l, out_r) = self.room.process(in_l, in_r, one_input);
            ring = ring
                .max((out_l - dry_gain * finite(in_l)).abs())
                .max((out_r - dry_gain * finite(in_r)).abs());
            peak = peak.max(out_l.abs()).max(out_r.abs());
            channels[0][i] = out_l;
            if channels.len() > 1 {
                channels[1][i] = out_r;
            }
        }

        // Anything beyond the pair the layout declares is a copy of the left, as nice-plug's
        // zero-filled extras would otherwise be silence.
        if channels.len() > 2 {
            let (head, rest) = channels.split_at_mut(1);
            for ch in rest.iter_mut().skip(1) {
                ch[..n].copy_from_slice(&head[0][..n]);
            }
        }

        self.telemetry.meter.publish(peak);
        self.telemetry.publish_ring(ring);
        self.telemetry.publish_levels(self.room.tap_levels());

        // **Quiet is `Normal`** (Off, or a parked Idle: the core is not run), and a ringing room is
        // its own count, recomputed every block and counted from now: the snap's remaining wait
        // plus its fade, so the host's tail ends where the room's does.
        if self.room.is_quiet() {
            ProcessStatus::Normal
        } else {
            ProcessStatus::Tail(self.room.tail_samples())
        }
    }
}

impl Plugin for MxmFxBucketVerb {
    const NAME: &'static str = crate::NAME;
    const VENDOR: &'static str = "mxm";
    const URL: &'static str = "https://mxm.dk";
    const EMAIL: &'static str = "plugins@mxm.dk";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    /// The pair mxm-bucket-delay and mxm-chorus-06 declare: **both have a stereo output**, line A
    /// left and B right by default. One in drives both lines; two in feed A and B their own.
    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
    ];

    /// An effect: no note port. Nothing here is played.
    const MIDI_INPUT: MidiConfig = MidiConfig::None;

    /// The room's smoothers and glides run per sample, and every transition is a fade it runs.
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = editor::MxmFxBucketVerbEditor;
    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    /// **An older project restores the movement off and the diffusers out** (the brief, §12 and
    /// §13): nice-plug restores only what a state names, so every parameter added after the room's
    /// thirty-two is written into an older state at its default, each as its own type, and into its
    /// loaded preset's baseline, which then stays clean (`preset::add_later_off`).
    fn filter_state(state: &mut PluginState) {
        preset::add_later_off(state);
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Self::Editor> {
        editor::create(self.params.clone(), self.telemetry.clone())
    }

    fn activate(
        &mut self,
        audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl ActivateContext<Self>,
    ) -> bool {
        let inputs = audio_io_layout
            .main_input_channels
            .map_or(1, |c| c.get() as usize);
        self.prepare(buffer_config.sample_rate, inputs);
        true
    }

    fn reset(&mut self) {
        // A host resets without a callback between (a bypass, a transport restart), and a
        // parameter flush may have moved a sync meanwhile: `settle` re-resolves both.
        self.settle();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let tempo = context.transport().tempo;
        self.process_block(buffer.as_slice(), tempo)
    }
}

impl ClapPlugin for MxmFxBucketVerb {
    /// Permanent. Reverse DNS of a domain the project owns.
    const CLAP_ID: &'static str = CLAP_ID;
    const CLAP_DESCRIPTION: Option<&'static str> = Some(
        "An experimental stereo reverb made of two bucket-brigade (BBD) lines: from single echoes and two corridors to a joined room, with twelve taps for its early reflections",
    );
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Reverb,
        ClapFeature::Stereo,
    ];

    // Its fifty factory presets, for a host to list and load (`mxm_preset::clap`).
    const CLAP_PRESETS: Option<ClapPresets> = Some(mxm_preset::clap::PRESETS);

    fn preset_loader(&self) -> Option<Arc<dyn ClapPresetLoader>> {
        Some(Arc::new(mxm_preset::clap::Loader(self.params.clone())))
    }
}

impl Vst3Plugin for MxmFxBucketVerb {
    /// Permanent, as `CLAP_ID` is: the CLAP id's hash written out, held to it by
    /// `identity::the_vst3_class_id_is_the_clap_ids_hash`.
    const VST3_CLASS_ID: [u8; 16] = [
        0xf5, 0x1c, 0xf5, 0x2e, 0x4c, 0xb6, 0x5a, 0x0b, 0xd4, 0x2a, 0x36, 0x51, 0xa7, 0x90, 0xdd,
        0x70,
    ];
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Fx, Vst3SubCategory::Reverb];
}

nice_export_clap!(MxmFxBucketVerb);
nice_export_vst3!(MxmFxBucketVerb);

/// The plugin's identity in each format.
#[cfg(test)]
mod identity {
    use super::*;
    use mxm_plugin_test::formats;

    #[test]
    fn the_clap_id_is_permanent_and_the_bundle_is_named_after_this_plugin() {
        assert_eq!(CLAP_ID, "dk.mxm.mxm-fx-bucket-verb");
        assert_eq!(CLAP_ID, format!("dk.mxm.{NAME}"));
        // `bundler.toml` names the same plugin: the one place the name is written outside this
        // crate, read by `xtask` at bundle time and never by the plugin.
        mxm_plugin_test::bundle::is_named(env!("CARGO_MANIFEST_DIR"), env!("CARGO_PKG_NAME"), NAME);
    }

    #[test]
    fn the_vst3_class_id_is_the_clap_ids_hash() {
        formats::the_vst3_class_id_is_the_clap_ids_hash::<MxmFxBucketVerb>();
    }

    #[test]
    fn the_vst3_categories_follow_the_clap_features() {
        formats::the_vst3_categories_follow_the_clap_features::<MxmFxBucketVerb>();
    }

    #[test]
    fn it_is_a_stereo_reverb_effect_with_both_layouts() {
        let features = <MxmFxBucketVerb as ClapPlugin>::CLAP_FEATURES;
        for feature in [
            ClapFeature::AudioEffect,
            ClapFeature::Reverb,
            ClapFeature::Stereo,
        ] {
            assert!(features.contains(&feature), "{feature:?}");
        }
        let layouts: Vec<(u32, u32)> = MxmFxBucketVerb::AUDIO_IO_LAYOUTS
            .iter()
            .map(|l| {
                (
                    l.main_input_channels.map_or(0, |c| c.get()),
                    l.main_output_channels.map_or(0, |c| c.get()),
                )
            })
            .collect();
        assert_eq!(layouts, [(1, 2), (2, 2)]);
    }

    /// What the editor says on hover speaks to the player about the sound, never about the machine
    /// or the code (`mxm_plugin_test::hover_text`).
    #[test]
    fn the_editor_speaks_to_the_player() {
        mxm_plugin_test::hover_text::speaks_to_the_player(env!("CARGO_MANIFEST_DIR"));
    }

    /// What a host's plugin browser shows speaks to the player (`mxm_plugin_test::hover_text`).
    #[test]
    fn the_host_description_speaks_to_the_player() {
        mxm_plugin_test::hover_text::host_description_speaks_to_the_player(env!(
            "CARGO_MANIFEST_DIR"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mxm_fx_bucket_verb_dsp::PHI;
    use nice_plug::params::InternalParamMut;

    const FS: f32 = 48_000.0;
    const BLOCK: usize = 256;

    fn plugin(inputs: usize) -> MxmFxBucketVerb {
        let mut plugin = MxmFxBucketVerb::default();
        plugin.prepare(FS, inputs);
        plugin
    }

    /// Sets a parameter by its normalised value, as a host's automation would, and lands it.
    fn set(plugin: &mut MxmFxBucketVerb, param: fn(&MxmFxBucketVerbParams) -> &FloatParam, v: f32) {
        let param = param(&plugin.params);
        unsafe {
            let _ = param._internal_set_normalized_value(param.preview_normalized(v));
        }
    }

    /// A deterministic noise burst, `len` samples at `amp`.
    fn noise(len: usize, amp: f32, seed: u32) -> Vec<f32> {
        let mut s = seed.max(1);
        (0..len)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                (s as f32 / u32::MAX as f32 * 2.0 - 1.0) * amp
            })
            .collect()
    }

    fn tone(n: usize, hz: f32, amp: f32) -> Vec<f32> {
        (0..n)
            .map(|i| amp * (core::f32::consts::TAU * hz * i as f32 / FS).sin())
            .collect()
    }

    /// One block of `left` (and `right`, for two inputs) through the block entry.
    fn block(
        plugin: &mut MxmFxBucketVerb,
        left: &[f32],
        right: &[f32],
    ) -> (Vec<f32>, Vec<f32>, ProcessStatus) {
        let mut l = left.to_vec();
        let mut r = right.to_vec();
        let status = {
            let mut refs: Vec<&mut [f32]> = vec![&mut l, &mut r];
            plugin.process_block(&mut refs, Some(120.0))
        };
        (l, r, status)
    }

    /// Runs `input` (mono, the right channel's buffer zeroed) through in blocks: both outputs and
    /// each block's status.
    fn run(
        plugin: &mut MxmFxBucketVerb,
        input: &[f32],
    ) -> (Vec<f32>, Vec<f32>, Vec<ProcessStatus>) {
        let (mut left, mut right, mut statuses) = (Vec::new(), Vec::new(), Vec::new());
        for chunk in input.chunks(BLOCK) {
            let (l, r, status) = block(plugin, chunk, &vec![0.0; chunk.len()]);
            left.extend(l);
            right.extend(r);
            statuses.push(status);
        }
        (left, right, statuses)
    }

    /// **The room's targets at Init are the brief's**, the controls the DSP is handed included: the
    /// DSP's own default room but for Mix, which the brief sets at 35 %.
    #[test]
    fn init_hands_the_room_the_briefs_room() {
        let plugin = plugin(1);
        let c = plugin.controls(None);
        let dsp = Controls::default();
        assert!((c.size_s - dsp.size_s).abs() < 1e-9, "{}", c.size_s);
        assert!((c.ratio - PHI).abs() < 1e-6, "{}", c.ratio);
        assert_eq!(c.couple, dsp.couple);
        assert_eq!(c.sign, dsp.sign);
        assert_eq!(c.decay_s, dsp.decay_s);
        assert_eq!(c.spread, dsp.spread);
        assert_eq!(c.bias, dsp.bias);
        assert_eq!(c.tone, dsp.tone);
        assert_eq!(c.drive, dsp.drive);
        assert_eq!(c.wobble, dsp.wobble);
        assert_eq!(c.wobble_rate_hz, dsp.wobble_rate_hz);
        assert_eq!(c.taps, dsp.taps);
        assert_eq!(c.level, dsp.level);
        assert_eq!(c.pan, dsp.pan);
        assert_eq!(c.mix, 0.35, "the brief's Mix");
        // §13: neither diffuser runs.
        assert_eq!((c.diffusion, c.density), (0.0, 0.0));
        assert_eq!(plugin.shape(), Shape::default(), "Chip 3328, Tracking");
        // The movement (§12): the LFOs at their rates and Sine, no route, the taps still.
        assert_eq!(c.lfo, dsp.lfo);
        assert_eq!(c.routing, dsp.routing);
        assert_eq!(c.motion, dsp.motion);
    }

    /// **The movement reaches the room as the parameters say**: the LFOs' rates in force (a sync
    /// resolved), their shapes, each route's presence and amount, and the tap motion's three.
    #[test]
    fn the_movement_reaches_the_room() {
        use mxm_fx_bucket_verb_dsp::LfoShape;
        use mxm_fx_bucket_verb_dsp::routing::{source, target};
        let plugin = plugin(1);
        let p = &plugin.params;
        fn set(param: &impl InternalParamMut, n: f32) {
            unsafe {
                let _ = param._internal_set_normalized_value(n);
            }
        }
        set(&p.lfo2.shape, 4.0 / 6.0);
        set(&p.lfo1.sync, 1.0);
        set(&p.lfo1.rate, 1.0);
        set(&p.routes.decay.lfo2_on, 1.0);
        set(&p.routes.decay.lfo2, 0.25);
        set(&p.routes.mix.lfo1, 1.0);
        set(&p.tap_motion, 0.5);
        set(&p.tap_smooth, 1.0);
        let c = plugin.controls(Some(120.0));
        assert_eq!(c.lfo[1].shape, LfoShape::Square);
        let sixteenth_triplet_or_faster = c.lfo[0].rate_hz;
        assert!(
            (sixteenth_triplet_or_faster - mxm_tempo::Division::ThirtySecond.hz(120.0) as f32)
                .abs()
                < 1e-3
        );
        assert!(c.routing.present[target::DECAY][source::LFO2]);
        assert_eq!(c.routing.amounts[target::DECAY][source::LFO2], -0.5);
        assert!(
            !c.routing.present[target::MIX][source::LFO1],
            "an amount without its presence is no route"
        );
        assert_eq!(c.motion.depth, 0.5);
        assert_eq!(c.motion.smooth, 1.0);
    }

    /// **Diffusion and Density reach the room as their knobs say**, and their routes as every
    /// route does (the brief, §13).
    #[test]
    fn diffusion_and_density_reach_the_room() {
        use mxm_fx_bucket_verb_dsp::routing::{source, target};
        let plugin = plugin(1);
        let p = &plugin.params;
        fn set(param: &impl InternalParamMut, n: f32) {
            unsafe {
                let _ = param._internal_set_normalized_value(n);
            }
        }
        set(&p.diffusion, 0.6);
        set(&p.density, 0.25);
        set(&p.routes.density.lfo1_on, 1.0);
        set(&p.routes.density.lfo1, 0.75);
        let c = plugin.controls(None);
        assert!((c.diffusion - 0.6).abs() < 1e-6, "{}", c.diffusion);
        assert!((c.density - 0.25).abs() < 1e-6, "{}", c.density);
        assert!(c.routing.present[target::DENSITY][source::LFO1]);
        assert_eq!(c.routing.amounts[target::DENSITY][source::LFO1], 0.5);
        assert!(!c.routing.present[target::DIFFUSION][source::LFO1]);
    }

    /// **The display's marks are the levels in force while the room runs, and none while it is
    /// quiet** (`Telemetry::tap_levels`).
    #[test]
    fn the_levels_in_force_reach_the_telemetry() {
        let mut plugin = plugin(1);
        assert_eq!(plugin.telemetry.tap_levels(), None, "a fresh room is quiet");
        unsafe {
            let _ = plugin.params.tap_motion._internal_set_normalized_value(1.0);
        }
        run(&mut plugin, &noise((0.5 * FS) as usize, 0.5, 4));
        let levels = plugin
            .telemetry
            .tap_levels()
            .expect("a running room's levels");
        assert!(
            levels.iter().flatten().any(|&l| l > 0.0 && l < 1.0),
            "the motion moved no tap: {levels:?}"
        );
        let mut off = MxmFxBucketVerb::default();
        set(&mut off, |p| &p.mix, 0.0);
        off.prepare(FS, 1);
        run(&mut off, &noise(4 * BLOCK, 0.5, 4));
        assert_eq!(
            off.telemetry.tap_levels(),
            None,
            "Off has no level in force"
        );
    }

    /// **Mix at zero is Off, and the proof is bit-exact through the block entry**: the output is
    /// the dry on both channels of the one-input layout and both of the two-input one, and the host
    /// is told `Normal`, from the first block of an instance opened at zero and after a live room is
    /// turned down to it.
    #[test]
    fn at_mix_zero_the_output_is_the_dry_to_the_bit_and_normal() {
        for inputs in [1, 2] {
            // Opened at zero.
            let mut fresh = MxmFxBucketVerb::default();
            set(&mut fresh, |p| &p.mix, 0.0);
            fresh.prepare(FS, inputs);
            let left = tone(4 * BLOCK, 330.0, 0.5);
            let right = tone(4 * BLOCK, 220.0, 0.4);
            for (l, r) in left.chunks(BLOCK).zip(right.chunks(BLOCK)) {
                let (ol, or, status) = block(&mut fresh, l, r);
                assert_eq!(ol, l, "{inputs} in: the dry did not pass untouched");
                let want = if inputs == 1 { l } else { r };
                assert_eq!(or, want, "{inputs} in: the right output is not its dry");
                assert_eq!(status, ProcessStatus::Normal);
            }

            // A live room, turned down to zero: the room fades its Mix out, then is Off.
            let mut live = plugin(inputs);
            run(&mut live, &noise((0.3 * FS) as usize, 0.5, 9));
            set(&mut live, |p| &p.mix, 0.0);
            run(&mut live, &tone((0.5 * FS) as usize, 330.0, 0.5));
            let probe = tone(8 * BLOCK, 330.0, 0.5);
            for chunk in probe.chunks(BLOCK) {
                let (ol, or, status) = block(&mut live, chunk, chunk);
                assert_eq!(ol, chunk, "{inputs} in: Off is not the dry");
                assert_eq!(or, chunk, "{inputs} in: Off is not the dry");
                assert_eq!(status, ProcessStatus::Normal);
            }
        }
    }

    /// **A ringing room is `Tail`, a parked one `Normal`**: after a burst the host is told a tail
    /// counted from now that covers the room's park, recomputed every block, and once the snap has
    /// parked the room the status is `Normal` and the output exact silence.
    #[test]
    fn a_ringing_room_is_tail_and_a_parked_one_is_normal() {
        let mut plugin = plugin(1);
        let (_, _, statuses) = run(&mut plugin, &noise((0.2 * FS) as usize, 0.5, 3));
        assert!(
            statuses.iter().all(|s| matches!(s, ProcessStatus::Tail(_))),
            "a room taking input rings: {statuses:?}"
        );

        let mut told: Option<usize> = None;
        let mut parked_at: Option<usize> = None;
        let mut heard_after_park = false;
        let silence = vec![0.0f32; BLOCK];
        // Init's wait is about 2.025 × 2 s plus a lap and the hold: well inside eight seconds.
        for k in 0..(8.0 * FS) as usize / BLOCK {
            let (l, r, status) = block(&mut plugin, &silence, &silence);
            match status {
                ProcessStatus::Tail(n) => {
                    assert!(
                        parked_at.is_none(),
                        "a tail again after the park, block {k}"
                    );
                    let end = (k + 1) * BLOCK + n as usize;
                    if let Some(first) = told {
                        // Counted from now: the end it names does not move while nothing changes.
                        assert!(
                            end.abs_diff(first) <= BLOCK,
                            "the tail's end moved from {first} to {end} at block {k}"
                        );
                    }
                    told.get_or_insert(end);
                }
                ProcessStatus::Normal => {
                    // The block the room parked in still holds the fade's last samples; every
                    // block after it is silence.
                    if parked_at.is_some() {
                        heard_after_park |= l.iter().chain(&r).any(|&s| s != 0.0);
                    }
                    parked_at.get_or_insert((k + 1) * BLOCK);
                }
                other => panic!("block {k}: {other:?}"),
            }
        }
        let told = told.expect("the host was told a tail");
        let parked = parked_at.expect("the room never parked");
        assert!(
            told + BLOCK >= parked,
            "the host was told the tail ends at {told}, the room parked at {parked}"
        );
        assert!(!heard_after_park, "a parked room is exact silence");
        let wait = mxm_fx_bucket_verb_dsp::SNAP_K * 2.0;
        assert!(
            parked as f64 / FS as f64 > wait,
            "parked at {} s, before the snap's wait of {wait} s",
            parked as f32 / FS
        );
    }

    /// **A non-finite input sample is a zero where it enters**: the block is what a zero would have
    /// made, bit for bit, status included, and the room recovers.
    #[test]
    fn a_non_finite_input_sample_is_a_zero() {
        fn same(
            p: &(Vec<f32>, Vec<f32>, ProcessStatus),
            r: &(Vec<f32>, Vec<f32>, ProcessStatus),
        ) -> bool {
            let bits =
                |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits());
            bits(&p.0, &r.0) && bits(&p.1, &r.1) && p.2 == r.2
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for inputs in [1, 2] {
                let mut poisoned = plugin(inputs);
                let mut reference = plugin(inputs);
                for chunk in tone((0.2 * FS) as usize, 220.0, 0.8).chunks(BLOCK) {
                    let p = block(&mut poisoned, chunk, chunk);
                    let r = block(&mut reference, chunk, chunk);
                    assert!(same(&p, &r));
                }
                let mut spiked = tone(BLOCK, 330.0, 0.5);
                let clean = spiked.clone();
                spiked[17] = bad;
                let mut zeroed = clean.clone();
                zeroed[17] = 0.0;
                let p = block(&mut poisoned, &spiked, &spiked);
                let r = block(&mut reference, &zeroed, &zeroed);
                assert!(
                    same(&p, &r),
                    "{bad}, {inputs} in: {:?} against {:?}",
                    p.2,
                    r.2
                );
                assert!(p.0.iter().chain(&p.1).all(|s| s.is_finite()));
                for (k, chunk) in tone((0.5 * FS) as usize, 330.0, 0.8)
                    .chunks(BLOCK)
                    .enumerate()
                {
                    let p = block(&mut poisoned, chunk, chunk);
                    let r = block(&mut reference, chunk, chunk);
                    assert!(same(&p, &r), "{bad}, {inputs} in: block {k} after it");
                }
            }
        }
    }

    /// **One in feeds both lines; two in feed A and B their own, never summed.** One in: whatever
    /// the second buffer held does not matter, and both outputs carry the room. Two in: the right
    /// input reaches the room (silencing it changes the output), and anti-correlated input is heard
    /// as loudly as correlated input, within 3 dB.
    #[test]
    fn both_layouts_and_nothing_is_summed() {
        let input = noise((0.5 * FS) as usize, 0.5, 5);
        let wet = |plugin: &mut MxmFxBucketVerb, left: &[f32], right: &[f32]| {
            set(plugin, |p| &p.mix, 1.0);
            let (mut l, mut r) = (Vec::new(), Vec::new());
            for (a, b) in left.chunks(BLOCK).zip(right.chunks(BLOCK)) {
                let (ol, or, _) = block(plugin, a, b);
                l.extend(ol);
                r.extend(or);
            }
            (l, r)
        };
        let energy = |x: &[f32]| x.iter().map(|s| f64::from(*s) * f64::from(*s)).sum::<f64>();

        let garbage = vec![0.7f32; input.len()];
        let zeros = vec![0.0f32; input.len()];
        let (al, ar) = wet(&mut plugin(1), &input, &garbage);
        let (bl, br) = wet(&mut plugin(1), &input, &zeros);
        assert_eq!((&al, &ar), (&bl, &br), "one in read the second buffer");
        assert!(
            energy(&al) > 1e-3 && energy(&ar) > 1e-3,
            "both outputs carry the room"
        );

        let inverted: Vec<f32> = input.iter().map(|s| -s).collect();
        let (cl, cr) = wet(&mut plugin(2), &input, &input);
        let (dl, dr) = wet(&mut plugin(2), &input, &zeros);
        let (el, er) = wet(&mut plugin(2), &input, &inverted);
        assert_ne!((&cl, &cr), (&dl, &dr), "two in ignored the right input");
        let correlated = energy(&cl) + energy(&cr);
        let anti = energy(&el) + energy(&er);
        let db = 10.0 * (anti / correlated).log10();
        assert!(
            db.abs() < 3.0,
            "anti-correlated input {db:+.1} dB against correlated"
        );
    }

    /// **Size sync puts A's last tap on the division**: the room's line A runs at the clock that
    /// makes the division its loop, and a host with no tempo gets the knob.
    #[test]
    fn size_sync_puts_line_a_on_the_division() {
        let mut plugin = plugin(1);
        unsafe {
            let _ = plugin.params.size_sync._internal_set_normalized_value(1.0);
            let _ = plugin.params.size._internal_set_normalized_value(1.0);
        }
        let eighth = mxm_tempo::Division::Eighth.seconds(120.0);
        assert!((plugin.controls(Some(120.0)).size_s - eighth).abs() < 1e-9);
        run(&mut plugin, &noise(4 * BLOCK, 0.5, 7));
        let [a, _] = plugin.room.readings();
        assert!(
            (a.loop_s - eighth).abs() < 2e-3,
            "line A's loop is {} s, the eighth {eighth} s",
            a.loop_s
        );
        assert_eq!(
            plugin.controls(None).size_s,
            f64::from(plugin.params.size.value())
        );
    }

    /// **A reset re-resolves the syncs from the last tempo seen, and activation forgets it.**
    #[test]
    fn a_reset_resolves_the_syncs_and_activation_forgets_the_tempo() {
        let mut plugin = plugin(1);
        unsafe {
            let _ = plugin.params.rate_sync._internal_set_normalized_value(1.0);
        }
        plugin.telemetry.publish_tempo(Some(120.0));
        plugin.reset();
        assert_eq!(plugin.telemetry.tempo(), Some(120.0));
        plugin.prepare(FS, 1);
        assert_eq!(
            plugin.telemetry.tempo(),
            None,
            "activation forgets the tempo"
        );
    }

    /// **Activation tells the editor the room's rate**, which clamps a small room's clocks, so the
    /// display can draw the delays in force (`editor::display`).
    #[test]
    fn activation_publishes_the_rooms_rate() {
        let mut plugin = MxmFxBucketVerb::default();
        assert_eq!(plugin.telemetry.sample_rate(), DEFAULT_SAMPLE_RATE);
        plugin.prepare(96_000.0, 2);
        assert_eq!(plugin.telemetry.sample_rate(), 96_000.0);
    }

    /// **The ring is the wet, and the meter the output**: dark at Off, lit by a playing room.
    #[test]
    fn the_ring_is_the_wet_the_room_added() {
        let mut off = MxmFxBucketVerb::default();
        set(&mut off, |p| &p.mix, 0.0);
        off.prepare(FS, 1);
        run(&mut off, &tone(8 * BLOCK, 330.0, 0.5));
        assert_eq!(off.telemetry.take_ring(), 0.0, "Off adds nothing");
        assert!(
            off.telemetry.meter.take() > 0.4,
            "the meter reads the output"
        );

        let mut on = plugin(1);
        run(&mut on, &tone((0.3 * FS) as usize, 330.0, 0.5));
        assert!(
            on.telemetry.take_ring() > 1e-3,
            "a playing room lights its paths"
        );
    }
}
