//! Every factory preset, rendered through the plugin itself, for the owner's ear (P6 of ops'
//! `plans/plan-mxm-fx-bucket-verb.md`): each preset loaded as a host loads it, on P1's four sounds,
//! one in, two out, at 120 BPM, so the tempo echo lands on its division.
//!
//! ```bash
//! cargo run -p mxm-fx-bucket-verb --release --example bucket_verb_preset_renders -- tools/data/presets
//! python3 tools/make_page.py tools/data/presets
//! python3 tools/echo_density.py --noiseless tools/data/presets
//! ```
//!
//! Prints each preset's peak on each sound; `tests/the_factory_bank.rs` holds the floor (no clip,
//! nothing inaudible), this is what the bank is chosen by. Each preset's `ir.wav` is rendered
//! **noiseless** (every chip's `silence_noise`, the lines' and the diffusers'), so the chips' hiss
//! cannot pass for diffusion in `tools/echo_density.py`; the sounds keep their noise, as heard.
//! With `ir` after the folder, only the impulse responses.

#[path = "../../../crates/mxm-fx-bucket-verb-dsp/examples/support/mod.rs"]
mod support;

use mxm_fx_bucket_verb::{MxmFxBucketVerb, preset};
use nice_plug::prelude::*;
use std::path::Path;
use support::{FS, samples, stimuli, write_wav};

/// How long each render runs past the end of its sound.
const TAIL_S: f64 = 5.0;
/// The tempo the host reports.
const TEMPO: f64 = 120.0;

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

/// A plugin with a preset loaded as a host loads one, then activated.
fn load(json: &str) -> MxmFxBucketVerb {
    let plugin = MxmFxBucketVerb::default();
    let parsed =
        preset::Preset::parse(json, mxm_fx_bucket_verb::CLAP_ID).expect("a factory preset");
    let host = ApplyingHost;
    let setter = ParamSetter::new(&host);
    let (writes, problems) = parsed.resolve(&*plugin.params);
    assert!(problems.is_empty(), "{}: {problems:?}", parsed.name);
    for (_, param, value) in writes {
        param.set(&setter, value);
    }
    let mut plugin = plugin;
    plugin.prepare_for_test(FS as f32, 1);
    plugin
}

/// One sound through the plugin, in blocks of 256, the left channel carrying the mono input.
fn render(plugin: &mut MxmFxBucketVerb, dry: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let n = dry.len() + samples(TAIL_S);
    let mut input = dry.to_vec();
    input.resize(n, 0.0);
    let (mut out_l, mut out_r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for block in input.chunks(256) {
        let mut l = block.to_vec();
        let mut r = vec![0.0f32; block.len()];
        {
            let mut channels: Vec<&mut [f32]> = vec![&mut l, &mut r];
            plugin.process_block_for_test(&mut channels, Some(TEMPO));
        }
        out_l.extend_from_slice(&l);
        out_r.extend_from_slice(&r);
    }
    (out_l, out_r)
}

fn slug(name: &str) -> String {
    name.to_lowercase().replace(' ', "-")
}

fn main() {
    let root = std::env::args()
        .nth(1)
        .expect("usage: bucket_verb_preset_renders <data dir>");
    let root = Path::new(&root);
    let ir_only = std::env::args().nth(2).as_deref() == Some("ir");
    let sounds = stimuli();
    for (id, _, dry) in &sounds {
        write_wav(&root.join("dry").join(format!("{id}.wav")), &[dry]);
    }
    let mut table = String::from("id\tname\twhat\n");
    println!(
        "{:<20} {}",
        "preset",
        sounds
            .iter()
            .map(|(_, l, _)| format!("{l:>12}"))
            .collect::<String>()
    );
    for (name, json) in preset::FACTORY_FILES.iter() {
        let id = slug(name);
        // **The wet's impulse response**, Mix at 100 %, for `tools/echo_density.py`: how soon a
        // preset's reflections fuse into a diffuse tail (the owner: "Just make the sounds more
        // diffuse").
        {
            let mut plugin = load(json);
            unsafe {
                use nice_plug::params::InternalParamMut;
                let v = plugin.params.mix.preview_normalized(1.0);
                let _ = plugin.params.mix._internal_set_normalized_value(v);
            }
            plugin.prepare_for_test(FS as f32, 1);
            // Noiseless, after the activation that builds the room's chips.
            let room = plugin.room_for_test();
            for line in room.lines_mut() {
                line.silence_noise();
            }
            for allpass in room.diffusers_mut() {
                allpass.chip_mut().silence_noise();
            }
            // A unit impulse, then `render`'s five seconds of silence.
            let (l, r) = render(&mut plugin, &[1.0]);
            write_wav(&root.join(&id).join("ir.wav"), &[&l, &r]);
        }
        let mut peaks = String::new();
        for (sid, _, dry) in sounds.iter().filter(|_| !ir_only) {
            let mut plugin = load(json);
            let (l, r) = render(&mut plugin, dry);
            assert!(
                l.iter().chain(&r).all(|s| s.is_finite()),
                "{name} on {sid}: not finite"
            );
            let peak = l.iter().chain(&r).fold(0f32, |m, s| m.max(s.abs()));
            peaks.push_str(&format!("{:>9.1} dBFS", 20.0 * peak.max(1e-9).log10()));
            write_wav(
                &root.join(&id).join("renders").join(format!("{sid}.wav")),
                &[&l, &r],
            );
        }
        let what = preset::Preset::parse(json, mxm_fx_bucket_verb::CLAP_ID)
            .map(|p| {
                [
                    "chip", "size", "ratio", "couple", "sign", "decay", "wobble", "mix",
                ]
                .iter()
                .filter_map(|k| p.params.get(*k).map(|v| format!("{k} {}", v.text)))
                .collect::<Vec<_>>()
                .join(", ")
            })
            .unwrap_or_default();
        table.push_str(&format!("{id}\t{name}\t{what}\n"));
        println!("{name:<20}{peaks}");
    }
    std::fs::write(root.join("settings.tsv"), table).unwrap();
    std::fs::write(
        root.join("header.json"),
        r#"{"title": "Bucket verb: the factory bank", "eyebrow": "mxm-fx-bucket-verb · P10 · fifty presets, diffused", "lede": "Each factory preset loaded as a host loads it, through the plugin, on P1's four sounds at 120 BPM: rooms, halls, chambers and plates, ambiences and washes, the chips' own spaces, then a few echoes and rings. Mono here (the page sums the two outputs); the stereo files are in each preset's renders folder."}"#,
    )
    .unwrap();
}
