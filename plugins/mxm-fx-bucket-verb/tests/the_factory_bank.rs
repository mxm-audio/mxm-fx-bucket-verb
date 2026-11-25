//! Every factory preset, played, and held to what a factory preset owes a player (the brief,
//! *Factory presets*: none may clip at −2 dBFS, none may be inaudible).
//!
//! `preset.rs`'s own tests read the files. This one **renders** them, as mxm-bucket-delay's
//! `tests/the_factory_bank.rs` does, because the two ways a preset can fail are not in its numbers:
//! it can be inaudible, every value what its author meant and the wet still buried; and it can clip,
//! the taps and a ring summing hotter than Mix suggests. `examples/bucket_verb_preset_renders.rs`
//! is what the bank is chosen by; this is the floor under it.

use mxm_fx_bucket_verb::{MxmFxBucketVerb, preset};
use nice_plug::params::InternalParamMut;
use nice_plug::prelude::*;

const FS: f32 = 48_000.0;

/// A host that applies what it is asked to.
struct ApplyingHost;

impl nice_plug::context::gui::GuiContextInner for ApplyingHost {
    // A test double has no host to ask for a restart (nice-plug 0.4).
    fn request_restart(&self) {}
    fn plugin_api(&self) -> PluginApi {
        PluginApi::Clap
    }
    unsafe fn raw_begin_set_parameter(&self, _param: nice_plug::params::internals::ParamPtr) {}
    unsafe fn raw_set_parameter_normalized(
        &self,
        param: nice_plug::params::internals::ParamPtr,
        value: f32,
    ) {
        unsafe {
            param._internal_set_normalized_value(value);
        }
    }
    unsafe fn raw_end_set_parameter(&self, _param: nice_plug::params::internals::ParamPtr) {}
    fn get_state(&self) -> PluginState {
        PluginState {
            version: String::new(),
            params: Default::default(),
            fields: Default::default(),
        }
    }
    fn set_state(&self, _: PluginState) {}
}

/// A plugin with a factory preset loaded as a host loads one, then activated, one in, two out.
fn load(text: &str) -> MxmFxBucketVerb {
    let mut plugin = MxmFxBucketVerb::default();
    let parsed =
        preset::Preset::parse(text, mxm_fx_bucket_verb::CLAP_ID).expect("a factory preset");
    let host = ApplyingHost;
    let setter = ParamSetter::new(&host);
    let (writes, problems) = parsed.resolve(&*plugin.params);
    assert!(problems.is_empty(), "{}: {problems:?}", parsed.name);
    for (_, param, value) in writes {
        param.set(&setter, value);
    }
    plugin.prepare_for_test(FS, 1);
    plugin
}

/// Both outputs, the input on the left, at 120 BPM.
fn run(plugin: &mut MxmFxBucketVerb, input: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(2 * input.len());
    for block in input.chunks(256) {
        let mut l = block.to_vec();
        let mut r = vec![0.0f32; block.len()];
        {
            let mut channels: Vec<&mut [f32]> = vec![&mut l, &mut r];
            plugin.process_block_for_test(&mut channels, Some(120.0));
        }
        out.extend_from_slice(&l);
        out.extend_from_slice(&r);
    }
    out
}

/// A held note at −2 dBFS with twelve harmonics, then silence for the room to ring into:
/// **program material, not a pure tone**, which would sum coherently through the taps as nothing
/// played does.
fn held_note(seconds: f32) -> Vec<f32> {
    let n = (seconds * FS) as usize;
    let norm: f32 = (1..=12).map(|h| 1.0 / h as f32).sum();
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / FS;
            let wave: f32 = (1..=12)
                .map(|h| (core::f32::consts::TAU * 220.0 * h as f32 * t).sin() / h as f32)
                .sum();
            0.8 * wave / norm
        })
        .collect();
    out.resize(n + (1.5 * FS) as usize, 0.0);
    out
}

/// **The brief's twenty-four**, in four groups of six.
#[test]
fn the_bank_is_the_briefs_twenty_four() {
    assert_eq!(preset::FACTORY_FILES.len(), 24);
}

/// **No factory preset clips on program material at −2 dBFS**, and none is ever non-finite.
#[test]
fn no_factory_preset_clips_on_an_ordinary_note() {
    let input = held_note(1.0);
    for (name, text) in preset::FACTORY_FILES.iter() {
        let out = run(&mut load(text), &input);
        assert!(out.iter().all(|s| s.is_finite()), "{name}: not finite");
        let peak = out.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
        assert!(
            peak < 1.0,
            "{name} peaks at {peak} on a note at -2 dBFS, over full scale"
        );
    }
}

/// **Every preset does something**: the wet it adds is audible against the dry it replaces.
#[test]
fn every_factory_preset_is_audibly_different_from_the_dry() {
    let input = held_note(1.0);
    for (name, text) in preset::FACTORY_FILES.iter() {
        let wet = run(&mut load(text), &input);
        // The same preset at Mix zero: the dry it would have passed.
        let mut dry_only = load(text);
        unsafe {
            let v = dry_only.params.mix.preview_normalized(0.0);
            let _ = dry_only.params.mix._internal_set_normalized_value(v);
        }
        dry_only.prepare_for_test(FS, 1);
        let dry = run(&mut dry_only, &input);
        let difference = wet
            .iter()
            .zip(&dry)
            .fold(0.0f32, |m, (w, d)| m.max((w - d).abs()));
        assert!(
            difference > 0.02,
            "{name} is indistinguishable from the dry: it changes a sample by {difference} at most"
        );
    }
}
