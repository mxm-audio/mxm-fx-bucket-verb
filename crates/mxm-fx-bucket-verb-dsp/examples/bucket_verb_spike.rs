//! P1's listening spike (ops' `plans/plan-mxm-fx-bucket-verb.md`): every control's axis varied about
//! Init, not crossed, through four stimuli; each setting's impulse response read by
//! `mxm-classic-verb-fit`.
//!
//! `cargo run --release --example bucket_verb_spike -- <data dir>` writes `dry/<stimulus>.wav`,
//! `<setting>/renders/<stimulus>.wav` (stereo, Mix 0.5), `settings.tsv` (each setting's name and what
//! it changes) and `analysis.tsv` (T30 per octave band, the tail's peakiness and periodicity, from a
//! wet-only impulse response with the chips' noise off).

#[path = "support/mod.rs"]
mod support;

use mxm_classic_verb_fit::{BandReading, DecayMethod, analyse_with_method};
use mxm_fx_bucket_verb_dsp::{Controls, FilterMode, Line, Noise, Return, Shape, Sign, TAPS};
use std::fmt::Write as _;
use std::path::Path;
use support::*;

/// The reference reverberation circuit's resistor ladder across the six taps (the delay's
/// `params::LADDER`, `research:effects/bucket-brigade-delay.md` §3): 0 to −3.5 dB.
const LADDER: [f32; TAPS] = [1.0, 0.909, 0.834, 0.769, 0.714, 0.667];

struct Setting {
    id: &'static str,
    name: &'static str,
    what: &'static str,
    shape: Shape,
    c: Controls,
}

fn settings() -> Vec<Setting> {
    let init = Controls::default();
    let s0 = Shape::default();
    let set = |id, name, what, shape: Shape, c: Controls| Setting {
        id,
        name,
        what,
        shape,
        c,
    };
    vec![
        set(
            "init",
            "Init",
            "MN3011s, Size 50 ms, Ratio φ, Couple 1, Sign minus, Decay 2 s, last taps only",
            s0,
            init,
        ),
        set(
            "chip-mn3007",
            "Chip MN3007",
            "1024 stages: the same room on a slower, darker clock",
            Shape {
                chip: Line::S1024,
                ..s0
            },
            init,
        ),
        set(
            "chip-mn3005",
            "Chip MN3005",
            "4096 stages: a faster, brighter clock, more grit",
            Shape {
                chip: Line::S4096,
                ..s0
            },
            init,
        ),
        set(
            "size-15",
            "Size 15 ms",
            "a small room: fast clock, bright",
            s0,
            Controls {
                size_s: 0.015,
                ..init
            },
        ),
        set(
            "size-150",
            "Size 150 ms",
            "a big room: slow clock, dark and grainy",
            s0,
            Controls {
                size_s: 0.150,
                ..init
            },
        ),
        set(
            "decay-1",
            "Decay 1 s",
            "",
            s0,
            Controls {
                decay_s: 1.0,
                ..init
            },
        ),
        set(
            "decay-6",
            "Decay 6 s",
            "",
            s0,
            Controls {
                decay_s: 6.0,
                ..init
            },
        ),
        set(
            "ratio-3-2",
            "Ratio 3/2",
            "a simple ratio: the lines' echoes line up",
            s0,
            Controls { ratio: 1.5, ..init },
        ),
        set(
            "ratio-1",
            "Ratio 1",
            "both lines at 50 ms",
            s0,
            Controls { ratio: 1.0, ..init },
        ),
        set(
            "couple-0",
            "Couple 0",
            "two corridors: each line fed back into itself only",
            s0,
            Controls {
                couple: 0.0,
                ..init
            },
        ),
        set(
            "couple-half",
            "Couple ½",
            "partly joined",
            s0,
            Controls {
                couple: 0.5,
                ..init
            },
        ),
        set(
            "sign-plus",
            "Sign plus",
            "no inverted return: the pile-up",
            s0,
            Controls {
                sign: Sign::Plus,
                ..init
            },
        ),
        set(
            "taps-ladder",
            "Taps open",
            "all six taps of each line to the output, at the reference ladder (Return Tail)",
            s0,
            Controls {
                taps: [LADDER, LADDER],
                ..init
            },
        ),
        set(
            "return-mix",
            "Return Mix",
            "taps open, and their mix feeds the room: denser",
            s0,
            Controls {
                taps: [LADDER, LADDER],
                ret: Return::Mix,
                ..init
            },
        ),
        set(
            "filter-fixed",
            "Filter fixed",
            "the 2 kHz echo-circuit filters: dark walls",
            Shape {
                filter: FilterMode::Fixed,
                ..s0
            },
            init,
        ),
        set(
            "bias-max",
            "Bias max",
            "the chips' trimmer at its end: grit",
            s0,
            Controls { bias: 1.0, ..init },
        ),
        set(
            "compander",
            "Compander",
            "the delay's compander on each line (noise answer 2)",
            Shape {
                noise: Noise::Compander,
                ..s0
            },
            init,
        ),
        set(
            "wobble",
            "Wobble",
            "half depth at 0.7 Hz: the clocks move, so does pitch",
            s0,
            Controls {
                wobble: 0.5,
                wobble_rate_hz: 0.7,
                ..init
            },
        ),
        set(
            "tone-dark",
            "Tone dark",
            "the tilt at −0.6",
            s0,
            Controls { tone: -0.6, ..init },
        ),
        set(
            "tone-bright",
            "Tone bright",
            "the tilt at +0.6",
            s0,
            Controls { tone: 0.6, ..init },
        ),
    ]
}

fn main() {
    let root = std::env::args()
        .nth(1)
        .expect("usage: bucket_verb_spike <data dir>");
    let root = Path::new(&root);
    let stim = stimuli();
    for (id, _, dry) in &stim {
        write_wav(&root.join("dry").join(format!("{id}.wav")), &[dry]);
    }
    let all = settings();
    let mut table = String::from("id\tname\twhat\n");
    let mut analysis = String::from("id\tbands T30 s (centre Hz: T30)\tpeakiness\tperiodicity\n");
    std::thread::scope(|scope| {
        let jobs: Vec<_> = all
            .iter()
            .map(|s| {
                let stim = &stim;
                scope.spawn(move || {
                    let mut lines = Vec::new();
                    for (id, _, dry) in stim {
                        let mut room = room(s.shape, &s.c, false);
                        let (l, r) = render(&mut room, dry, samples(4.0), |_, _| {});
                        write_wav(
                            &root.join(s.id).join("renders").join(format!("{id}.wav")),
                            &[&l, &r],
                        );
                        let peak = l.iter().chain(&r).fold(0f32, |m, v| m.max(v.abs()));
                        lines.push(format!("{:<13} {:<6} peak {:.3}", s.id, id, peak));
                    }
                    // The wet-only impulse response, noise off, read by the collection's analyser.
                    let c = Controls { mix: 1.0, ..s.c };
                    let mut room = room(s.shape, &c, true);
                    let mut imp = vec![0f32; 1];
                    imp[0] = 0.5;
                    let (l, r) = render(&mut room, &imp, samples(1.5 * c.decay_s + 1.0), |_, _| {});
                    write_wav(&root.join("ir").join(format!("{}.wav", s.id)), &[&l, &r]);
                    // The analyser reads recordings, whose decay ends in a noise floor; a noiseless
                    // response falls to exact zero and is refused. A seeded floor 140 dB under full
                    // scale gives it one, far below anything read.
                    let mut dither = Rng(0xd1_7e_12);
                    let l: Vec<f32> = l.iter().map(|v| v + 1e-7 * dither.next()).collect();
                    let r: Vec<f32> = r.iter().map(|v| v + 1e-7 * dither.next()).collect();
                    let row =
                        match analyse_with_method(&[&l, &r], FS as f32, DecayMethod::Uncompensated)
                        {
                            Ok(a) => {
                                let mut bands = String::new();
                                for b in &a.bands {
                                    let t30 = match &b.reading {
                                        BandReading::Measured(d) => {
                                            d.t30_s.map(|t| format!("{t:.2}")).unwrap_or("—".into())
                                        }
                                        other => format!("{other:?}").chars().take(18).collect(),
                                    };
                                    let _ = write!(bands, "{:.0}: {}  ", b.centre_hz, t30);
                                }
                                let tex = a.texture_b.as_ref().or(a.texture_a.as_ref());
                                format!(
                                    "{}\t{}\t{}\t{}",
                                    s.id,
                                    bands.trim_end(),
                                    tex.and_then(|t| t.peakiness)
                                        .map(|p| format!("{p:.2}"))
                                        .unwrap_or("—".into()),
                                    tex.and_then(|t| t.periodicity)
                                        .map(|p| format!("{p:.2}"))
                                        .unwrap_or("—".into())
                                )
                            }
                            Err(e) => format!("{}\trefused: {e:?}\t—\t—", s.id),
                        };
                    (lines, row)
                })
            })
            .collect();
        for (s, j) in all.iter().zip(jobs) {
            let (lines, row) = j.join().unwrap();
            for l in lines {
                println!("{l}");
            }
            let _ = writeln!(table, "{}\t{}\t{}", s.id, s.name, s.what);
            let _ = writeln!(analysis, "{row}");
        }
    });
    std::fs::write(root.join("settings.tsv"), table).unwrap();
    std::fs::write(root.join("analysis.tsv"), &analysis).unwrap();
    print!("{analysis}");
}
