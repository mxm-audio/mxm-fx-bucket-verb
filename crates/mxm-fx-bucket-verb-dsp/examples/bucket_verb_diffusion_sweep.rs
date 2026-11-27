//! **What Diffusion and Density do to the room's echo density** (P9 of ops'
//! `plans/plan-mxm-fx-bucket-verb.md`; the brief, §13): the wet impulse response, noiseless, over
//! Size, Diffusion and Density, and over the loop allpasses' candidate fractions of their lines'
//! loops (`room::LOOP_FRACTIONS` is chosen from these), written for `tools/echo_density.py`.
//!
//! The room is the bank's: dense taps, Ratio φ, Couple 100 %, Decay 2.5 s.
//!
//! With `fractions` after the folder, the candidate pairs alone at Density 100 % across the bank's
//! Ratios: a pair whose delays meet at a Ratio (A's `f_A·L` against B's `f_B·L/R`) echoes the two
//! lines together there, so each is tried where the bank plays.
//!
//! With `cascades`, two input allpasses a cascade against four, at Diffusion 100 %.
//!
//! `cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_diffusion_sweep -- tools/data/diffusion-sweep [fractions | cascades]`
//! then `python3 tools/echo_density.py tools/data/diffusion-sweep`.

#[path = "support/mod.rs"]
mod support;

use mxm_fx_bucket_verb_dsp::room::LOOP_FRACTIONS;
use mxm_fx_bucket_verb_dsp::{Controls, PHI, Shape, TAPS};
use std::path::Path;
use support::*;

/// The fractions tried, A's then B's: the provisional pair, and shorter and longer pairs, each two
/// incommensurate numbers.
const CANDIDATES: [[f64; 2]; 4] = [LOOP_FRACTIONS, [0.093, 0.144], [0.247, 0.382], [0.33, 0.52]];

/// Pairs whose delays stay apart at the bank's Ratios (φ in 44 of the fifty; 1, 1.27, 1.41 and 1.5):
/// the delays' ratio at φ is √2, about 2.3, about 1.36 and, for reference, about 1.
const PAIRS: [[f64; 2]; 4] = [[0.100, 0.1144], [0.13, 0.09], [0.10, 0.119], [0.093, 0.144]];
const RATIOS: [f64; 5] = [PHI, 1.0, 1.27, 1.41, 1.5];

fn dense() -> [[f32; TAPS]; 2] {
    [
        [0.45, 0.60, 0.50, 0.65, 0.55, 1.0],
        [0.50, 0.45, 0.65, 0.55, 0.60, 1.0],
    ]
}

/// The candidate pairs at Density 100 %, Diffusion 0, across the bank's Ratios.
fn pairs(root: &Path) {
    let mut table = String::from("id\tname\twhat\n");
    for size_ms in [50.0, 100.0, 200.0] {
        for (r, &ratio) in RATIOS.iter().enumerate() {
            for (f, pair) in PAIRS.iter().enumerate() {
                let id = format!("s{size_ms:03}-r{r}-p{f}");
                let c = Controls {
                    size_s: size_ms / 1000.0,
                    ratio,
                    decay_s: 2.5,
                    taps: dense(),
                    mix: 1.0,
                    density: 1.0,
                    ..Controls::default()
                };
                let mut room = room(Shape::default(), &c, true);
                room.set_loop_fractions(*pair);
                let (l, rr) = render(&mut room, &[1.0], samples(1.5), |_, _| {});
                write_wav(&root.join(&id).join("ir.wav"), &[&l, &rr]);
                table.push_str(&format!("{id}\t{id}\t{pair:?} at {ratio}\n"));
            }
        }
    }
    std::fs::write(root.join("settings.tsv"), table).unwrap();
}

/// Two input allpasses a cascade against four (the plan's P9b, if CPU asks for it): Dattorro's
/// short pair, his long pair, and all four, at Diffusion 100 %, Density 0 and 100 %.
fn cascades(root: &Path) {
    let mut table = String::from("id\tname\twhat\n");
    for size_ms in [20.0, 50.0, 100.0, 200.0] {
        for (name, run) in [
            ("all", [true; 4]),
            ("short", [true, true, false, false]),
            ("long", [false, false, true, true]),
        ] {
            for density in [0.0f32, 1.0] {
                let id = format!("s{size_ms:03}-{name}-n{:03.0}", density * 100.0);
                let c = Controls {
                    size_s: size_ms / 1000.0,
                    decay_s: 2.5,
                    taps: dense(),
                    mix: 1.0,
                    diffusion: 1.0,
                    density,
                    ..Controls::default()
                };
                let mut room = room(Shape::default(), &c, true);
                room.set_input_cascade(run);
                let (l, rr) = render(&mut room, &[1.0], samples(1.5), |_, _| {});
                write_wav(&root.join(&id).join("ir.wav"), &[&l, &rr]);
                table.push_str(&format!("{id}\t{id}\t{run:?}\n"));
            }
        }
    }
    std::fs::write(root.join("settings.tsv"), table).unwrap();
}

fn main() {
    let root = std::env::args()
        .nth(1)
        .expect("usage: bucket_verb_diffusion_sweep <data dir>");
    let root = Path::new(&root);
    match std::env::args().nth(2).as_deref() {
        Some("fractions") => return pairs(root),
        Some("cascades") => return cascades(root),
        _ => {}
    }
    let dense = dense();
    let mut table = String::from("id\tname\twhat\n");
    for size_ms in [20.0, 50.0, 100.0, 200.0] {
        for diffusion in [0.0f32, 0.5, 1.0] {
            for density in [0.0f32, 0.5, 0.9, 1.0] {
                let fractions: &[[f64; 2]] = if density == 0.0 {
                    &CANDIDATES[..1]
                } else {
                    &CANDIDATES
                };
                for (f, fraction) in fractions.iter().enumerate() {
                    let id = format!(
                        "s{size_ms:03}-d{:03.0}-n{:03.0}{}",
                        diffusion * 100.0,
                        density * 100.0,
                        if density == 0.0 {
                            String::new()
                        } else {
                            format!("-f{f}")
                        }
                    );
                    let c = Controls {
                        size_s: size_ms / 1000.0,
                        decay_s: 2.5,
                        taps: dense,
                        mix: 1.0,
                        diffusion,
                        density,
                        ..Controls::default()
                    };
                    let mut r = room(Shape::default(), &c, true);
                    r.set_loop_fractions(*fraction);
                    let (l, rr) = render(&mut r, &[1.0], samples(1.5), |_, _| {});
                    write_wav(&root.join(&id).join("ir.wav"), &[&l, &rr]);
                    table.push_str(&format!("{id}\t{id}\t{fraction:?}\n"));
                }
            }
        }
    }
    std::fs::write(root.join("settings.tsv"), table).unwrap();
}
