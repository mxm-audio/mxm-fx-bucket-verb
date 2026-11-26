//! Where the room is diffuse (P8's fifty, the owner: "Just make the sounds more diffuse"): its
//! wet impulse response over Size, Ratio, Spread and the taps, Couple 100 % and Decay 4 s, written
//! for `tools/echo_density.py`. A two-line room's echoes multiply only as its laps combine, so its
//! density is set mostly by how many laps fit in the time the ear judges it over.
//!
//! `cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_density_sweep -- tools/data/density-sweep`
//! then `python3 tools/echo_density.py tools/data/density-sweep`.

#[path = "support/mod.rs"]
mod support;

use mxm_fx_bucket_verb_dsp::{Controls, PHI, Shape, TAPS};
use std::path::Path;
use support::*;

fn main() {
    let root = std::env::args()
        .nth(1)
        .expect("usage: bucket_verb_density_sweep <data dir>");
    let root = Path::new(&root);
    let dense: [[f32; TAPS]; 2] = [
        [0.45, 0.60, 0.50, 0.65, 0.55, 1.0],
        [0.50, 0.45, 0.65, 0.55, 0.60, 1.0],
    ];
    let last_only: [[f32; TAPS]; 2] = [[0.0, 0.0, 0.0, 0.0, 0.0, 1.0]; 2];
    let mut table = String::from("id\tname\twhat\n");
    for size_ms in [10.0, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0, 70.0, 100.0] {
        for (rname, ratio) in [("phi", PHI), ("1.27", 1.27), ("1.41", 1.41), ("0.78", 0.78)] {
            for spread in [1.0f32, 2.0] {
                for (tname, taps) in [("dense", dense), ("last", last_only)] {
                    if tname == "last" && (spread != 1.0 || rname != "phi") {
                        continue;
                    }
                    let id = format!("s{size_ms:03}-r{rname}-sp{:.0}-{tname}", spread * 100.0);
                    let c = Controls {
                        size_s: size_ms / 1000.0,
                        ratio,
                        decay_s: 4.0,
                        spread,
                        taps,
                        mix: 1.0,
                        ..Controls::default()
                    };
                    let mut r = room(Shape::default(), &c, true);
                    let mut impulse = vec![0.0f32; 1];
                    impulse[0] = 1.0;
                    let (l, rr) = render(&mut r, &impulse, samples(1.5), |_, _| {});
                    write_wav(&root.join(&id).join("ir.wav"), &[&l, &rr]);
                    table.push_str(&format!("{id}\t{id}\t\n"));
                }
            }
        }
    }
    std::fs::write(root.join("settings.tsv"), table).unwrap();
}
