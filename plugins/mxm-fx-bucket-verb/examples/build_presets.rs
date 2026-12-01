//! The factory bank: fifty presets, diffuse first, written from the table below (the brief,
//! *Factory presets*; P8 of ops' `plans/plan-mxm-fx-bucket-verb.md`), re-tuned with Diffusion and
//! Density at P10.
//!
//! ```bash
//! cargo run -p mxm-fx-bucket-verb --release --example build_presets
//! ```
//!
//! **This file is the source; `presets/*.json` and `presets/order.txt` are its output**, as
//! mxm-bucket-delay's bank is. Each patch says what it is in the panel's own words, and each
//! parameter's own parser turns the words into the stored value, so a value that looks right and is
//! not cannot be typed: a string a parameter refuses is a panic naming the patch, the id and the
//! text. What a patch does not mention keeps **Init**'s value, so each entry reads as its difference
//! from the room P1 heard.
//!
//! Regenerating overwrites the files: change a patch here, run this, then render the bank
//! (`bucket_verb_preset_renders`) and listen.

use mxm_fx_bucket_verb::params::{MxmFxBucketVerbParams, SIZE_SYNC};
use mxm_preset::{Category, Preset};
use nice_plug::prelude::*;
use std::path::PathBuf;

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

/// One patch: a file name, a display name, and what it changes about Init.
struct Patch {
    slug: &'static str,
    name: &'static str,
    /// `(parameter id, the value written the way the panel writes it)`.
    set: Vec<(&'static str, String)>,
}

/// **The Size that selects a division** while Size sync follows the host: synced, the knob's
/// position picks one of `SIZE_SYNC`'s divisions, so a synced patch stores that position, written
/// here as the milliseconds the knob reads there with sync off.
fn at(division: &str) -> String {
    let division = mxm_tempo::Division::parse(division)
        .filter(|&d| SIZE_SYNC.span.contains(d))
        .unwrap_or_else(|| panic!("{division} is not one of Size sync's divisions"));
    let params = MxmFxBucketVerbParams::default();
    let seconds = params.size.preview_plain(SIZE_SYNC.position(division));
    format!("{:.3} ms", seconds * 1000.0)
}

type Set = &'static [(&'static str, &'static str)];

/// **Early reflections**: taps 1 to 5 of both lines opened, a few of them lightly ...
const ER_LIGHT: Set = &[
    ("a_tap2", "25 %"),
    ("a_tap4", "35 %"),
    ("b_tap3", "30 %"),
    ("b_tap5", "25 %"),
];
/// ... every one of them at a room's levels ...
const ER_ROOM: Set = &[
    ("a_tap1", "20 %"),
    ("a_tap2", "30 %"),
    ("a_tap3", "25 %"),
    ("a_tap4", "35 %"),
    ("a_tap5", "30 %"),
    ("b_tap1", "25 %"),
    ("b_tap2", "20 %"),
    ("b_tap3", "35 %"),
    ("b_tap4", "25 %"),
    ("b_tap5", "30 %"),
];
/// ... and every one high, the densest the taps make.
const ER_DENSE: Set = &[
    ("a_tap1", "45 %"),
    ("a_tap2", "60 %"),
    ("a_tap3", "50 %"),
    ("a_tap4", "65 %"),
    ("a_tap5", "55 %"),
    ("b_tap1", "50 %"),
    ("b_tap2", "45 %"),
    ("b_tap3", "65 %"),
    ("b_tap4", "55 %"),
    ("b_tap5", "60 %"),
];

/// **The tap motion as a diffuser**: a smooth random glide, so the reflections shimmer rather than
/// step (the owner's newDAWn trial: a stepped motion clicked at 2 ms).
const SHIMMER: Set = &[("tap_smooth", "100 %")];

/// **A slow drift of the clock**: LFO 1, a smooth random glide, on Size by a hair, which smears
/// the room's modes as a hall's air does. Size's route spans its whole travel, so a hair it is.
const DRIFT: Set = &[
    ("lfo1_shape", "Smooth random"),
    ("lfo1_rate", "0.15 Hz"),
    ("mod_size_lfo1on", "On"),
    ("mod_size_lfo1", "1 %"),
];

impl Patch {
    /// One more value, computed rather than typed.
    fn and(mut self, id: &'static str, value: String) -> Self {
        self.set.push((id, value));
        self
    }
}

/// A patch: its file, its name, and what it changes about Init, from shared parts and its own.
fn patch(
    slug: &'static str,
    name: &'static str,
    parts: &[Set],
    own: &[(&'static str, &str)],
) -> Patch {
    let mut set: Vec<(&'static str, String)> = parts
        .iter()
        .flat_map(|part| part.iter().map(|(id, v)| (*id, (*v).to_owned())))
        .collect();
    set.extend(own.iter().map(|(id, v)| (*id, (*v).to_owned())));
    Patch { slug, name, set }
}

/// **Fifty, diffuse first** (the brief, *Factory presets*; the owner, 2026-11-25: "Just make the
/// sounds more diffuse", "Reverb focused"): rooms, halls, chambers and plates, ambiences and washes,
/// the chips' own lo-fi spaces, and a few echoes and rings that show what the other controls do.
///
/// **Diffusion and Density where they fit, the bank still a bucket brigade's** (the owner,
/// 2026-11-27: "Update the presets to use it where it fits. We still want to keep them bbd like"):
/// enough Diffusion to take the slap off the onset, and the echoes and rings none, Echo hall's
/// Density aside, which blurs its repeats into a hall. **The rooms and the chips' own spaces take the
/// least Diffusion that brings the onset to 0.7** (the owner, 2026-12-01: "raise diffusion"), Bright
/// room, which never reaches it, all of it. Each is a chip allpass, so what they add is the chips'
/// own filtering and hiss.
fn catalogue() -> Vec<Patch> {
    vec![
        // ---- Rooms: Couple 100 %, Sign Minus, the taps' early reflections and a light motion;
        //      the least Diffusion that brings the onset to 0.7, a little Density.
        patch(
            "small-room",
            "Small room",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "22 ms"),
                ("decay", "0.8 s"),
                ("diffusion", "85 %"),
                ("density", "30 %"),
                ("tap_motion", "10 %"),
                ("tap_rate", "1.5 Hz"),
                ("wobble", "5 %"),
                ("rate", "0.4 Hz"),
                ("mix", "22 %"),
            ],
        ),
        patch(
            "wood-room",
            "Wood room",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "22 ms"),
                ("decay", "1.0 s"),
                ("diffusion", "85 %"),
                ("density", "35 %"),
                ("tone", "-15 %"),
                ("tap_motion", "15 %"),
                ("tap_rate", "0.8 Hz"),
                ("mix", "25 %"),
            ],
        ),
        patch(
            "bright-room",
            "Bright room",
            &[ER_ROOM, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "18 ms"),
                ("decay", "0.9 s"),
                ("diffusion", "100 %"),
                ("density", "30 %"),
                ("tone", "+15 %"),
                ("tap_motion", "12 %"),
                ("tap_rate", "2 Hz"),
                ("mix", "22 %"),
            ],
        ),
        patch(
            "studio-room",
            "Studio room",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "20 ms"),
                ("decay", "0.6 s"),
                ("diffusion", "80 %"),
                ("density", "25 %"),
                ("tap_motion", "8 %"),
                ("mix", "20 %"),
            ],
        ),
        patch(
            "drum-room",
            "Drum room",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "24 ms"),
                ("decay", "1.1 s"),
                ("diffusion", "95 %"),
                ("density", "30 %"),
                ("bias", "+20 %"),
                ("drive", "+3.0 dB"),
                ("tap_motion", "10 %"),
                ("mix", "25 %"),
            ],
        ),
        patch(
            "live-room",
            "Live room",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "25 ms"),
                ("ratio", "1.27"),
                ("decay", "1.4 s"),
                ("diffusion", "90 %"),
                ("density", "40 %"),
                ("tap_motion", "15 %"),
                ("tap_rate", "0.7 Hz"),
                ("wobble", "6 %"),
                ("rate", "0.3 Hz"),
                ("mix", "25 %"),
            ],
        ),
        patch(
            "big-room",
            "Big room",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "28 ms"),
                ("ratio", "φ"),
                ("decay", "1.8 s"),
                ("diffusion", "90 %"),
                ("density", "45 %"),
                ("tap_motion", "18 %"),
                ("tap_rate", "0.5 Hz"),
                ("wobble", "8 %"),
                ("rate", "0.3 Hz"),
                ("mix", "28 %"),
            ],
        ),
        patch(
            "dark-room",
            "Dark room",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "1024"),
                ("size", "45 ms"),
                ("decay", "1.6 s"),
                ("diffusion", "75 %"),
                ("density", "40 %"),
                ("tone", "-30 %"),
                ("tap_motion", "12 %"),
                ("mix", "28 %"),
            ],
        ),
        patch(
            "tiled-room",
            "Tiled room",
            &[ER_DENSE],
            &[
                ("chip", "4096"),
                ("size", "16 ms"),
                ("decay", "1.2 s"),
                ("diffusion", "95 %"),
                ("density", "20 %"),
                ("tone", "+20 %"),
                ("tap_motion", "20 %"),
                ("tap_smooth", "40 %"),
                ("tap_rate", "3 Hz"),
                ("mix", "22 %"),
            ],
        ),
        patch(
            "gritty-room",
            "Gritty room",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "1024"),
                ("size", "30 ms"),
                ("decay", "1.0 s"),
                ("diffusion", "85 %"),
                ("density", "30 %"),
                ("bias", "+60 %"),
                ("drive", "+9.0 dB"),
                ("tap_motion", "10 %"),
                ("mix", "25 %"),
            ],
        ),
        // ---- Halls: long Sizes, Diffusion and Density making their laps a tail, Spread, the motion
        //      and Wobble smearing the modes.
        patch(
            "hall",
            "Hall",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "45 ms"),
                ("decay", "3.0 s"),
                ("diffusion", "80 %"),
                ("density", "60 %"),
                ("spread", "100 %"),
                ("tap_motion", "15 %"),
                ("tap_rate", "0.4 Hz"),
                ("wobble", "8 %"),
                ("rate", "0.25 Hz"),
                ("mix", "30 %"),
                ("a_level", "-1.0 dB"),
                ("b_level", "-1.0 dB"),
            ],
        ),
        patch(
            "concert-hall",
            "Concert hall",
            &[ER_DENSE, SHIMMER, DRIFT],
            &[
                ("size", "55 ms"),
                ("ratio", "φ"),
                ("decay", "3.5 s"),
                ("diffusion", "85 %"),
                ("density", "65 %"),
                ("tap_motion", "18 %"),
                ("tap_rate", "0.3 Hz"),
                ("wobble", "10 %"),
                ("rate", "0.2 Hz"),
                ("mix", "30 %"),
                ("a_level", "-2.5 dB"),
                ("b_level", "-2.5 dB"),
            ],
        ),
        patch(
            "large-hall",
            "Large hall",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "65 ms"),
                ("decay", "5.0 s"),
                ("diffusion", "85 %"),
                ("density", "70 %"),
                ("spread", "100 %"),
                ("tap_motion", "20 %"),
                ("tap_rate", "0.4 Hz"),
                ("wobble", "10 %"),
                ("rate", "0.2 Hz"),
                ("mix", "32 %"),
                ("a_level", "-1.0 dB"),
                ("b_level", "-1.0 dB"),
            ],
        ),
        patch(
            "dark-hall",
            "Dark hall",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "1024"),
                ("size", "60 ms"),
                ("decay", "5.5 s"),
                ("diffusion", "80 %"),
                ("density", "65 %"),
                ("tone", "-25 %"),
                ("tap_motion", "15 %"),
                ("wobble", "10 %"),
                ("rate", "0.3 Hz"),
                ("mix", "33 %"),
            ],
        ),
        patch(
            "bright-hall",
            "Bright hall",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "40 ms"),
                ("decay", "3.2 s"),
                ("diffusion", "80 %"),
                ("density", "60 %"),
                ("tone", "+15 %"),
                ("tap_motion", "15 %"),
                ("tap_rate", "0.6 Hz"),
                ("wobble", "6 %"),
                ("mix", "28 %"),
            ],
        ),
        patch(
            "stone-hall",
            "Stone hall",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "45 ms"),
                ("ratio", "1.41"),
                ("decay", "6.0 s"),
                ("diffusion", "75 %"),
                ("density", "55 %"),
                ("bias", "-30 %"),
                ("tap_motion", "12 %"),
                ("mix", "30 %"),
                ("a_level", "-1.5 dB"),
                ("b_level", "-1.5 dB"),
            ],
        ),
        patch(
            "empty-hall",
            "Empty hall",
            &[ER_DENSE, SHIMMER, DRIFT],
            &[
                ("chip", "4096"),
                ("size", "70 ms"),
                ("decay", "7.0 s"),
                ("diffusion", "85 %"),
                ("density", "75 %"),
                ("spread", "100 %"),
                ("tap_motion", "25 %"),
                ("tap_rate", "0.25 Hz"),
                ("wobble", "12 %"),
                ("rate", "0.15 Hz"),
                ("mix", "35 %"),
                ("a_level", "-1.0 dB"),
                ("b_level", "-1.0 dB"),
            ],
        ),
        patch(
            "small-hall",
            "Small hall",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "35 ms"),
                ("decay", "2.2 s"),
                ("diffusion", "75 %"),
                ("density", "50 %"),
                ("tap_motion", "15 %"),
                ("wobble", "6 %"),
                ("rate", "0.3 Hz"),
                ("mix", "26 %"),
            ],
        ),
        // ---- Chambers and plates: plates are short Sizes made dense by every tap, the motion and
        //      the most Diffusion.
        patch(
            "chamber",
            "Chamber",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "24 ms"),
                ("ratio", "1.27"),
                ("decay", "2.0 s"),
                ("diffusion", "70 %"),
                ("density", "50 %"),
                ("tap_motion", "15 %"),
                ("tap_rate", "1 Hz"),
                ("wobble", "6 %"),
                ("mix", "26 %"),
                ("a_level", "-1.5 dB"),
                ("b_level", "-1.5 dB"),
            ],
        ),
        patch(
            "echo-chamber",
            "Echo chamber",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "30 ms"),
                ("decay", "2.6 s"),
                ("diffusion", "70 %"),
                ("density", "45 %"),
                ("tap_motion", "20 %"),
                ("tap_smooth", "80 %"),
                ("mix", "28 %"),
                ("a_level", "-1.0 dB"),
                ("b_level", "-1.0 dB"),
            ],
        ),
        patch(
            "plate",
            "Plate",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "12 ms"),
                ("decay", "2.2 s"),
                ("diffusion", "90 %"),
                ("density", "60 %"),
                ("tone", "+10 %"),
                ("tap_motion", "25 %"),
                ("tap_rate", "2.5 Hz"),
                ("wobble", "6 %"),
                ("rate", "0.8 Hz"),
                ("mix", "25 %"),
            ],
        ),
        patch(
            "bright-plate",
            "Bright plate",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "10 ms"),
                ("decay", "1.6 s"),
                ("diffusion", "85 %"),
                ("density", "50 %"),
                ("tone", "+25 %"),
                ("tap_motion", "30 %"),
                ("tap_rate", "3 Hz"),
                ("mix", "22 %"),
            ],
        ),
        patch(
            "dark-plate",
            "Dark plate",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "14 ms"),
                ("decay", "2.8 s"),
                ("diffusion", "90 %"),
                ("density", "60 %"),
                ("tone", "-20 %"),
                ("tap_motion", "25 %"),
                ("tap_rate", "2 Hz"),
                ("mix", "25 %"),
            ],
        ),
        patch(
            "long-plate",
            "Long plate",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "16 ms"),
                ("decay", "4.5 s"),
                ("diffusion", "95 %"),
                ("density", "70 %"),
                ("tap_motion", "30 %"),
                ("tap_rate", "1.5 Hz"),
                ("wobble", "8 %"),
                ("rate", "0.6 Hz"),
                ("mix", "28 %"),
            ],
        ),
        patch(
            "vocal-plate",
            "Vocal plate",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "13 ms"),
                ("decay", "1.8 s"),
                ("diffusion", "85 %"),
                ("density", "50 %"),
                ("tone", "+5 %"),
                ("tap_motion", "20 %"),
                ("tap_rate", "2 Hz"),
                ("mix", "20 %"),
            ],
        ),
        patch(
            "drum-plate",
            "Drum plate",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "11 ms"),
                ("decay", "1.2 s"),
                ("diffusion", "80 %"),
                ("density", "45 %"),
                ("drive", "+3.0 dB"),
                ("tap_motion", "25 %"),
                ("tap_smooth", "70 %"),
                ("tap_rate", "3 Hz"),
                ("mix", "22 %"),
            ],
        ),
        // ---- Ambiences and washes: from a breath of space to decays that do not end, the long
        //      ones on long Sizes with Diffusion and Density high.
        patch(
            "ambience",
            "Ambience",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "25 ms"),
                ("decay", "0.5 s"),
                ("diffusion", "60 %"),
                ("density", "30 %"),
                ("tap_motion", "15 %"),
                ("mix", "18 %"),
            ],
        ),
        patch(
            "wash",
            "Wash",
            &[ER_DENSE, SHIMMER, DRIFT],
            &[
                ("size", "45 ms"),
                ("decay", "9.0 s"),
                ("diffusion", "95 %"),
                ("density", "80 %"),
                ("tap_motion", "30 %"),
                ("tap_rate", "0.3 Hz"),
                ("wobble", "15 %"),
                ("rate", "0.2 Hz"),
                ("mix", "40 %"),
                ("a_level", "-4.5 dB"),
                ("b_level", "-4.5 dB"),
            ],
        ),
        patch(
            "cloud",
            "Cloud",
            &[ER_DENSE, SHIMMER, DRIFT],
            &[
                ("chip", "4096"),
                ("size", "35 ms"),
                ("decay", "12 s"),
                ("diffusion", "100 %"),
                ("density", "90 %"),
                ("spread", "120 %"),
                ("tap_motion", "40 %"),
                ("tap_rate", "0.5 Hz"),
                ("wobble", "15 %"),
                ("mix", "45 %"),
                ("a_level", "-3.5 dB"),
                ("b_level", "-3.5 dB"),
            ],
        ),
        patch(
            "endless",
            "Endless",
            &[ER_DENSE, SHIMMER, DRIFT],
            &[
                ("size", "50 ms"),
                ("decay", "20 s"),
                ("diffusion", "90 %"),
                ("density", "85 %"),
                ("tap_motion", "30 %"),
                ("wobble", "12 %"),
                ("rate", "0.1 Hz"),
                ("mix", "40 %"),
                ("a_level", "-6.0 dB"),
                ("b_level", "-6.0 dB"),
            ],
        ),
        patch(
            "air",
            "Air",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "18 ms"),
                ("decay", "6.0 s"),
                ("diffusion", "85 %"),
                ("density", "65 %"),
                ("tone", "+20 %"),
                ("tap_motion", "35 %"),
                ("tap_rate", "4 Hz"),
                ("mix", "30 %"),
            ],
        ),
        patch(
            "underwater",
            "Underwater",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "1024"),
                ("size", "60 ms"),
                ("decay", "6.0 s"),
                ("diffusion", "70 %"),
                ("density", "60 %"),
                ("tone", "-50 %"),
                ("wobble", "30 %"),
                ("rate", "0.3 Hz"),
                ("tap_motion", "20 %"),
                ("mix", "40 %"),
                ("a_level", "-1.0 dB"),
                ("b_level", "-1.0 dB"),
            ],
        ),
        patch(
            "haze",
            "Haze",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "1024"),
                ("size", "50 ms"),
                ("decay", "4.0 s"),
                ("diffusion", "70 %"),
                ("density", "55 %"),
                ("bias", "+40 %"),
                ("wobble", "20 %"),
                ("rate", "0.5 Hz"),
                ("tap_motion", "20 %"),
                ("mix", "35 %"),
                ("a_level", "-1.5 dB"),
                ("b_level", "-1.5 dB"),
            ],
        ),
        patch(
            "slow-bloom",
            "Slow bloom",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "50 ms"),
                ("decay", "10 s"),
                ("diffusion", "90 %"),
                ("density", "75 %"),
                ("tap_motion", "25 %"),
                ("tap_rate", "0.15 Hz"),
                ("mix", "40 %"),
                ("a_level", "-1.5 dB"),
                ("b_level", "-1.5 dB"),
            ],
        ),
        patch(
            "pad-space",
            "Pad space",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "4096"),
                ("size", "40 ms"),
                ("decay", "8.0 s"),
                ("diffusion", "85 %"),
                ("density", "75 %"),
                ("tap_motion", "25 %"),
                ("wobble", "10 %"),
                ("lfo2_shape", "Smooth random"),
                ("lfo2_rate", "0.1 Hz"),
                ("mod_tone_lfo2on", "On"),
                ("mod_tone_lfo2", "10 %"),
                ("mix", "38 %"),
                ("a_level", "-2.5 dB"),
                ("b_level", "-2.5 dB"),
            ],
        ),
        patch(
            "frozen-hall",
            "Frozen hall",
            &[ER_DENSE, SHIMMER, DRIFT],
            &[
                ("size", "60 ms"),
                ("decay", "20 s"),
                ("diffusion", "90 %"),
                ("density", "85 %"),
                ("tap_motion", "30 %"),
                ("wobble", "8 %"),
                ("mix", "45 %"),
                ("a_level", "-3.0 dB"),
                ("b_level", "-3.0 dB"),
            ],
        ),
        // ---- The chips' own spaces: slow clocks, the trimmer off its minimum, dark walls; the least
        //      Diffusion that brings the onset to 0.7.
        patch(
            "bucket-room",
            "Bucket room",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "1024"),
                ("size", "60 ms"),
                ("decay", "2.0 s"),
                ("diffusion", "95 %"),
                ("density", "30 %"),
                ("bias", "+50 %"),
                ("drive", "+6.0 dB"),
                ("tap_motion", "15 %"),
                ("mix", "30 %"),
            ],
        ),
        patch(
            "lo-fi-hall",
            "Lo-fi hall",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "1024"),
                ("filter", "Fixed"),
                ("size", "70 ms"),
                ("decay", "5.0 s"),
                ("diffusion", "80 %"),
                ("density", "50 %"),
                ("tone", "-20 %"),
                ("tap_motion", "20 %"),
                ("wobble", "12 %"),
                ("mix", "35 %"),
                ("a_level", "-1.5 dB"),
                ("b_level", "-1.5 dB"),
            ],
        ),
        patch(
            "dusty-chamber",
            "Dusty chamber",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "1024"),
                ("size", "70 ms"),
                ("decay", "3.0 s"),
                ("diffusion", "100 %"),
                ("density", "35 %"),
                ("bias", "-60 %"),
                ("drive", "+9.0 dB"),
                ("tap_motion", "15 %"),
                ("mix", "30 %"),
            ],
        ),
        patch(
            "wobbly-room",
            "Wobbly room",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "25 ms"),
                ("decay", "2.5 s"),
                ("diffusion", "95 %"),
                ("density", "35 %"),
                ("wobble", "50 %"),
                ("rate", "1.2 Hz"),
                ("tap_motion", "15 %"),
                ("mix", "30 %"),
                ("a_level", "-1.5 dB"),
                ("b_level", "-1.5 dB"),
            ],
        ),
        patch(
            "seasick-hall",
            "Seasick hall",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "30 ms"),
                ("decay", "4.0 s"),
                ("diffusion", "100 %"),
                ("density", "45 %"),
                ("wobble", "70 %"),
                ("rate", "0.35 Hz"),
                ("mix", "32 %"),
                ("a_level", "-1.5 dB"),
                ("b_level", "-1.5 dB"),
            ],
        ),
        patch(
            "grainy-plate",
            "Grainy plate",
            &[ER_DENSE, SHIMMER],
            &[
                ("chip", "1024"),
                ("size", "14 ms"),
                ("decay", "2.2 s"),
                ("diffusion", "70 %"),
                ("density", "45 %"),
                ("bias", "+80 %"),
                ("drive", "+12.0 dB"),
                ("tap_motion", "25 %"),
                ("mix", "25 %"),
            ],
        ),
        patch(
            "radio-room",
            "Radio room",
            &[ER_ROOM],
            &[
                ("chip", "1024"),
                ("filter", "Fixed"),
                ("size", "30 ms"),
                ("decay", "1.2 s"),
                ("diffusion", "65 %"),
                ("tone", "+40 %"),
                ("bias", "+40 %"),
                ("mix", "30 %"),
            ],
        ),
        patch(
            "warm-chamber",
            "Warm chamber",
            &[ER_DENSE, SHIMMER],
            &[
                ("size", "24 ms"),
                ("decay", "2.4 s"),
                ("diffusion", "90 %"),
                ("density", "45 %"),
                ("tone", "-15 %"),
                ("drive", "+4.0 dB"),
                ("tap_motion", "15 %"),
                ("mix", "28 %"),
            ],
        ),
        // ---- Echoes into rooms, a tempo space, and the rings: what the other controls do, their
        //      echoes discrete (a loop allpass would also smear a synced echo past its division).
        patch(
            "echo-hall",
            "Echo hall",
            &[ER_LIGHT, SHIMMER],
            &[
                ("couple", "50 %"),
                ("size", "250 ms"),
                ("decay", "4.0 s"),
                ("density", "60 %"),
                ("a_tap4", "50 %"),
                ("tap_motion", "15 %"),
                ("mix", "30 %"),
            ],
        ),
        patch(
            "slap-room",
            "Slap room",
            &[ER_ROOM, SHIMMER],
            &[
                ("couple", "60 %"),
                ("size", "110 ms"),
                ("decay", "1.2 s"),
                ("tap_motion", "10 %"),
                ("mix", "28 %"),
            ],
        ),
        patch(
            "tempo-space",
            "Tempo space",
            &[ER_ROOM, SHIMMER],
            &[
                ("size_sync", "On"),
                ("decay", "3.0 s"),
                ("tap_motion", "20 %"),
                ("tap_sync", "On"),
                ("mix", "30 %"),
            ],
        )
        .and("size", at("1/8")),
        patch(
            "metal-room",
            "Metal room",
            &[ER_ROOM, SHIMMER],
            &[
                ("sign", "Plus"),
                ("ratio", "1"),
                ("size", "9 ms"),
                ("decay", "2.0 s"),
                ("tap_motion", "20 %"),
                ("mix", "25 %"),
            ],
        ),
        patch(
            "fifth-ring",
            "Fifth ring",
            &[],
            &[
                ("sign", "Plus"),
                ("ratio", "3/2"),
                ("size", "12 ms"),
                ("decay", "3.0 s"),
                ("mix", "28 %"),
            ],
        ),
        patch(
            "drunk-tank",
            "Drunk tank",
            &[ER_LIGHT, SHIMMER],
            &[
                ("sign", "Plus"),
                ("ratio", "1"),
                ("size", "30 ms"),
                ("decay", "5.0 s"),
                ("wobble", "60 %"),
                ("rate", "1.2 Hz"),
                ("tap_motion", "15 %"),
                ("mix", "30 %"),
                ("a_level", "-3.5 dB"),
                ("b_level", "-3.5 dB"),
            ],
        ),
    ]
}

fn main() {
    let patches = catalogue();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("presets");
    std::fs::create_dir_all(&dir).expect("the presets directory");
    // The table is the whole bank: a file it no longer names goes, so a dropped patch cannot linger.
    for entry in std::fs::read_dir(&dir).expect("the presets directory") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|e| e == "json") {
            std::fs::remove_file(&path).expect("removing an old preset");
        }
    }

    // Every slug and every name its own: two files with one name is a browser with a duplicate
    // row, and two patches with one slug is one file silently overwriting another.
    for (i, patch) in patches.iter().enumerate() {
        for other in &patches[i + 1..] {
            assert_ne!(patch.slug, other.slug, "two patches share a file name");
            assert_ne!(patch.name, other.name, "two patches share a display name");
        }
    }

    let host = ApplyingHost;
    let setter = ParamSetter::new(&host);
    let mut order = String::new();

    for patch in &patches {
        // A fresh Init each time: a preset states its difference from Init.
        let params = MxmFxBucketVerbParams::default();
        let all = params.all_parameters();
        for (id, text) in &patch.set {
            let (_, param) = all
                .iter()
                .find(|(pid, _)| pid == id)
                .unwrap_or_else(|| panic!("{}: `{id}` is not a parameter", patch.name));
            let normalised = param.parse(text).unwrap_or_else(|| {
                panic!(
                    "{}: `{id}` will not accept {text:?}; it formats as {:?}",
                    patch.name,
                    param.text()
                )
            });
            param.set(&setter, normalised);
        }
        let preset = Preset::capture(patch.name, Category::Fx, &params);
        std::fs::write(dir.join(format!("{}.json", patch.slug)), preset.to_json())
            .expect("writing the preset");
        order.push_str(&format!("{}.json\n", patch.slug));
    }
    std::fs::write(dir.join("order.txt"), order).expect("writing order.txt");
    println!("{} presets written to {}", patches.len(), dir.display());
}
