//! The factory bank: twenty-four presets in the brief's four groups of six, written from the table
//! below (the brief, *Factory presets*; P6 of ops' `plans/plan-mxm-fx-bucket-verb.md`).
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

fn p(slug: &'static str, name: &'static str, set: &[(&'static str, &str)]) -> Patch {
    Patch {
        slug,
        name,
        set: set.iter().map(|(id, v)| (*id, (*v).to_owned())).collect(),
    }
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

/// An echo: Couple at zero, line A alone, in the middle. Line B still runs, unheard.
const ECHO: &[(&str, &str)] = &[("couple", "0 %"), ("b_level", "Off"), ("a_pan", "C")];

/// Two corridors: Couple at zero, both lines, A left and B right (Init's pans).
const CORRIDOR: &[(&str, &str)] = &[("couple", "0 %")];

fn with(
    base: &[(&'static str, &'static str)],
    set: &[(&'static str, &str)],
) -> Vec<(&'static str, String)> {
    base.iter()
        .chain(set)
        .map(|(id, v)| (*id, (*v).to_owned()))
        .collect()
}

fn catalogue() -> Vec<Patch> {
    let mut all = Vec::new();
    let patch = |slug, name, set| Patch { slug, name, set };

    // ---- Echoes: Couple 0, one line heard. A single slap, a run of repeats, the six taps, the
    // dark walls, a tempo echo and the grit.
    all.push(patch(
        "slap",
        "Slap",
        with(
            ECHO,
            &[("size", "110 ms"), ("decay", "0.35 s"), ("mix", "30 %")],
        ),
    ));
    all.push(patch(
        "bucket-echo",
        "Bucket echo",
        with(
            ECHO,
            &[
                ("chip", "4096"),
                ("size", "250 ms"),
                ("decay", "3.0 s"),
                ("mix", "30 %"),
            ],
        ),
    ));
    all.push(patch(
        "six-taps",
        "Six taps",
        with(
            ECHO,
            &[
                ("size", "220 ms"),
                ("decay", "0.5 s"),
                ("a_tap1", "35 %"),
                ("a_tap2", "50 %"),
                ("a_tap3", "65 %"),
                ("a_tap4", "80 %"),
                ("a_tap5", "90 %"),
                ("mix", "35 %"),
            ],
        ),
    ));
    all.push(patch(
        "dark-repeats",
        "Dark repeats",
        with(
            ECHO,
            &[
                ("chip", "1024"),
                ("filter", "Fixed"),
                ("size", "200 ms"),
                ("decay", "4.0 s"),
                ("tone", "-30 %"),
                ("mix", "30 %"),
            ],
        ),
    ));
    {
        let mut set = with(
            ECHO,
            &[
                ("chip", "4096"),
                ("size_sync", "On"),
                ("decay", "2.5 s"),
                ("mix", "30 %"),
            ],
        );
        set.push(("size", at("1/8")));
        all.push(patch("eighth-echo", "Eighth echo", set));
    }
    all.push(patch(
        "grit-echo",
        "Grit echo",
        with(
            ECHO,
            &[
                ("chip", "1024"),
                ("size", "160 ms"),
                ("decay", "2.0 s"),
                ("bias", "+70 %"),
                ("drive", "+12.0 dB"),
                ("mix", "30 %"),
            ],
        ),
    ));

    // ---- Corridors: Couple 0, both lines, short Sizes: the flutter, at φ and at simple ratios.
    all.push(patch(
        "corridor",
        "Corridor",
        with(
            CORRIDOR,
            &[("size", "30 ms"), ("decay", "1.5 s"), ("mix", "30 %")],
        ),
    ));
    all.push(patch(
        "stairwell",
        "Stairwell",
        with(
            CORRIDOR,
            &[
                ("size", "55 ms"),
                ("ratio", "3/2"),
                ("decay", "2.5 s"),
                ("mix", "30 %"),
            ],
        ),
    ));
    all.push(patch(
        "octave-flutter",
        "Octave flutter",
        with(
            CORRIDOR,
            &[
                ("chip", "4096"),
                ("size", "18 ms"),
                ("ratio", "2"),
                ("decay", "1.2 s"),
                ("mix", "30 %"),
            ],
        ),
    ));
    all.push(patch(
        "unison-flutter",
        "Unison flutter",
        with(
            CORRIDOR,
            &[
                ("size", "40 ms"),
                ("ratio", "1"),
                ("decay", "1.8 s"),
                ("spread", "60 %"),
                ("a_pan", "L60"),
                ("b_pan", "R60"),
                ("mix", "30 %"),
            ],
        ),
    ));
    all.push(patch(
        "tiled-corridor",
        "Tiled corridor",
        with(
            CORRIDOR,
            &[
                ("chip", "4096"),
                ("size", "10 ms"),
                ("decay", "0.9 s"),
                ("tone", "+25 %"),
                ("mix", "25 %"),
            ],
        ),
    ));
    all.push(patch(
        "long-corridor",
        "Long corridor",
        with(
            CORRIDOR,
            &[
                ("size", "120 ms"),
                ("ratio", "0.618"),
                ("decay", "4.0 s"),
                ("mix", "30 %"),
            ],
        ),
    ));

    // ---- Rooms: Couple 100 %, Sign Minus (Init's), from small and bright on the 4096 to large and
    // dark on the 1024, early reflections from the taps.
    all.push(p(
        "small-bright-room",
        "Small bright room",
        &[
            ("chip", "4096"),
            ("size", "14 ms"),
            ("decay", "0.7 s"),
            ("a_tap3", "40 %"),
            ("b_tap4", "30 %"),
            ("mix", "25 %"),
        ],
    ));
    all.push(p(
        "room",
        "Room",
        &[
            ("size", "32 ms"),
            ("decay", "1.3 s"),
            ("a_tap2", "30 %"),
            ("a_tap4", "40 %"),
            ("b_tap3", "35 %"),
            ("mix", "28 %"),
        ],
    ));
    all.push(p(
        "chamber",
        "Chamber",
        &[
            ("size", "55 ms"),
            ("decay", "2.2 s"),
            ("a_tap3", "40 %"),
            ("b_tap2", "30 %"),
            ("b_tap5", "40 %"),
            ("wobble", "8 %"),
            ("rate", "0.3 Hz"),
            ("mix", "30 %"),
        ],
    ));
    all.push(p(
        "hall",
        "Hall",
        &[
            ("chip", "4096"),
            ("size", "90 ms"),
            ("decay", "3.5 s"),
            ("a_tap2", "30 %"),
            ("a_tap5", "40 %"),
            ("b_tap3", "30 %"),
            ("wobble", "12 %"),
            ("rate", "0.25 Hz"),
            ("mix", "32 %"),
        ],
    ));
    all.push(p(
        "dark-hall",
        "Dark hall",
        &[
            ("chip", "1024"),
            ("size", "140 ms"),
            ("decay", "6.0 s"),
            ("tone", "-25 %"),
            ("wobble", "10 %"),
            ("rate", "0.3 Hz"),
            ("mix", "35 %"),
        ],
    ));
    all.push(p(
        "bucket-cathedral",
        "Bucket cathedral",
        &[
            ("chip", "1024"),
            ("size", "250 ms"),
            ("decay", "14 s"),
            ("spread", "150 %"),
            ("wobble", "15 %"),
            ("rate", "0.2 Hz"),
            ("mix", "40 %"),
        ],
    ));

    // ---- Rings and warble: Sign Plus at Ratio 1, 3/2 and 2, and Wobble wide: the metallic and the
    // seasick.
    all.push(p(
        "metal-ring",
        "Metal ring",
        &[
            ("sign", "Plus"),
            ("ratio", "1"),
            ("size", "8 ms"),
            ("decay", "2.0 s"),
            ("mix", "30 %"),
        ],
    ));
    all.push(p(
        "fifth-ring",
        "Fifth ring",
        &[
            ("sign", "Plus"),
            ("ratio", "3/2"),
            ("size", "12 ms"),
            ("decay", "3.0 s"),
            ("mix", "30 %"),
        ],
    ));
    all.push(p(
        "octave-ring",
        "Octave ring",
        &[
            ("sign", "Plus"),
            ("chip", "4096"),
            ("ratio", "2"),
            ("size", "20 ms"),
            ("decay", "2.5 s"),
            ("mix", "30 %"),
        ],
    ));
    all.push(p(
        "seasick",
        "Seasick",
        &[
            ("size", "80 ms"),
            ("decay", "4.0 s"),
            ("wobble", "80 %"),
            ("rate", "0.4 Hz"),
            ("mix", "35 %"),
        ],
    ));
    all.push(p(
        "warble-room",
        "Warble room",
        &[
            ("size", "40 ms"),
            ("decay", "2.0 s"),
            ("wobble", "50 %"),
            ("rate", "3.0 Hz"),
            ("mix", "30 %"),
        ],
    ));
    all.push(p(
        "drunk-tank",
        "Drunk tank",
        &[
            ("sign", "Plus"),
            ("ratio", "1"),
            ("size", "30 ms"),
            ("decay", "5.0 s"),
            ("wobble", "60 %"),
            ("rate", "1.2 Hz"),
            ("mix", "30 %"),
        ],
    ));

    all
}

fn main() {
    let patches = catalogue();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("presets");
    std::fs::create_dir_all(&dir).expect("the presets directory");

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
