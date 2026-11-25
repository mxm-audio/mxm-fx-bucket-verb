//! Tone's pivot, for the owner to choose by ear before P4 (the brief, §5): the room at Init (Mix
//! 35 %) with the tilt dark and bright about 400, 800 and 1600 Hz, beside it flat.
//!
//! The tilt sits at the room's input, applied once and before the lines, and Mix is a crossfade, so
//! the input tilted about any pivot through a room set flat, crossfaded with the untouched dry, is
//! exactly the room's own tilt about that pivot.
//!
//! `cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_tilt_pivots -- tools/data/tilt`
//! then `python3 tools/make_page.py tools/data/tilt`.

#[path = "support/mod.rs"]
mod support;

use mxm_fx_bucket_verb_dsp::tilt::Tilt;
use mxm_fx_bucket_verb_dsp::{Controls, Shape};
use std::path::Path;
use support::*;

const MIX: f32 = 0.35;
const TONE: f32 = 0.6;

fn main() {
    let root = std::env::args()
        .nth(1)
        .expect("usage: bucket_verb_tilt_pivots <data dir>");
    let root = Path::new(&root);
    let stim = stimuli();
    for (id, _, dry) in &stim {
        write_wav(&root.join("dry").join(format!("{id}.wav")), &[dry]);
    }
    let mut settings = vec![(
        "flat".to_string(),
        "Flat".to_string(),
        "Tone at its centre, the input untouched".to_string(),
        0.0,
        0.0,
    )];
    for pivot in [400.0, 800.0, 1600.0] {
        settings.push((
            format!("dark-{pivot}"),
            format!("Dark, {pivot} Hz"),
            format!("Tone −{TONE}, the tilt about {pivot} Hz"),
            pivot,
            -TONE,
        ));
        settings.push((
            format!("bright-{pivot}"),
            format!("Bright, {pivot} Hz"),
            format!("Tone +{TONE}, the tilt about {pivot} Hz"),
            pivot,
            TONE,
        ));
    }
    let mut table = String::from("id\tname\twhat\n");
    for (id, name, what, pivot, tone) in &settings {
        table.push_str(&format!("{id}\t{name}\t{what}\n"));
        for (sid, _, dry) in &stim {
            let mut tilt = Tilt::with_pivot(FS as f32, if *pivot > 0.0 { *pivot } else { 800.0 });
            let tilted: Vec<f32> = dry.iter().map(|x| tilt.process(*x, *tone)).collect();
            let c = Controls {
                mix: 1.0,
                ..Controls::default()
            };
            let mut r = room(Shape::default(), &c, false);
            let (wl, wr) = render(&mut r, &tilted, samples(4.0), |_, _| {});
            let at = |i: usize| dry.get(i).copied().unwrap_or(0.0);
            let l: Vec<f32> = (0..wl.len())
                .map(|i| (1.0 - MIX) * at(i) + MIX * wl[i])
                .collect();
            let rr: Vec<f32> = (0..wr.len())
                .map(|i| (1.0 - MIX) * at(i) + MIX * wr[i])
                .collect();
            write_wav(
                &root.join(id).join("renders").join(format!("{sid}.wav")),
                &[&l, &rr],
            );
        }
        println!("{id}");
    }
    std::fs::write(root.join("settings.tsv"), table).unwrap();
    std::fs::write(
        root.join("header.json"),
        r#"{"title": "Bucket verb: Tone's pivot", "eyebrow": "mxm-fx-bucket-verb · before P4 · the tilt's pivot, by ear", "lede": "The room at Init (Mix 35 %) with Tone dark and bright, the tilt about 400, 800 and 1600 Hz, beside it flat. The pivot is where the two halves cross: lower, and dark keeps only the lows while bright keeps most of the middle; higher, dark keeps the middle too while bright keeps only the top. Mono here; the stereo files are in each setting's renders folder."}"#,
    )
    .unwrap();
}
