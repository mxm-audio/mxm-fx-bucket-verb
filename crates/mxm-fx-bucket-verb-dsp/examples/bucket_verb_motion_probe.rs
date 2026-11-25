//! What the tap motion does to the wet (the owner, 2026-11-25: "When i run the lfo on the lines it
//! quickly goes into noise and randomness"): Init's room, wet alone, still and with Motion at a few
//! settings, with the chips' noise and without, so what the motion adds can be told from the hiss it
//! lets through.
//!
//! `cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_motion_probe -- tools/data/motion-probe`

#[path = "support/mod.rs"]
mod support;

use mxm_fx_bucket_verb_dsp::routing::{Routing, source, target};
use mxm_fx_bucket_verb_dsp::{Controls, LfoControls, Shape, TapMotion};
use mxm_lfo::LfoShape;
use std::path::Path;
use support::*;

fn main() {
    let root = std::env::args()
        .nth(1)
        .expect("usage: bucket_verb_motion_probe <data dir>");
    let root = Path::new(&root);
    let settings: [(&str, f32, f32, f32); 6] = [
        ("still", 0.0, 1.0, 0.0),
        ("m50-r1-s0", 0.5, 1.0, 0.0),
        ("m100-r1-s0", 1.0, 1.0, 0.0),
        ("m100-r1-s100", 1.0, 1.0, 1.0),
        ("m100-r8-s0", 1.0, 8.0, 0.0),
        ("m100-r8-s100", 1.0, 8.0, 1.0),
    ];
    let stim: Vec<_> = stimuli()
        .into_iter()
        .filter(|(id, _, _)| matches!(*id, "snare" | "chord"))
        .collect();
    for (id, _, dry) in &stim {
        write_wav(&root.join("dry").join(format!("{id}.wav")), &[dry]);
    }
    println!(
        "{:<14} {:>6} {:>8} {:>10} {:>10} {:>10}",
        "setting", "sound", "chips", "rms dB", ">6 kHz dB", ">12 kHz dB"
    );
    for (name, depth, rate_hz, smooth) in settings {
        for silent in [false, true] {
            for (sid, _, dry) in &stim {
                let c = Controls {
                    mix: 1.0,
                    motion: TapMotion {
                        depth,
                        rate_hz,
                        smooth,
                    },
                    ..Controls::default()
                };
                let mut r = room(Shape::default(), &c, silent);
                let (l, rr) = render(&mut r, dry, samples(4.0), |_, _| {});
                let tag = if silent { "noiseless" } else { "chips" };
                write_wav(
                    &root
                        .join(format!("{name}-{tag}"))
                        .join("renders")
                        .join(format!("{sid}.wav")),
                    &[&l, &rr],
                );
                // The wet from 0.3 s to 2.5 s: the room ringing, the motion moving it.
                let a = samples(0.3);
                let b = samples(2.5).min(l.len());
                let x: Vec<f32> = (a..b).map(|i| 0.5 * (l[i] + rr[i])).collect();
                let rms = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
                // High bands by first differences, a cheap high-pass: what clicks and zipper add.
                let d1: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
                let d2: Vec<f32> = d1.windows(2).map(|w| w[1] - w[0]).collect();
                let e = |v: &[f32]| {
                    10.0 * ((v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).max(1e-20))
                        .log10()
                };
                println!(
                    "{name:<14} {sid:>6} {:>8} {:>10.1} {:>10.1} {:>10.1}",
                    if silent { "silent" } else { "noisy" },
                    20.0 * rms.max(1e-10).log10(),
                    e(&d1),
                    e(&d2)
                );
            }
        }
    }

    // The LFOs on the lines' clocks: Size and Ratio, the routes that move them, beside Wobble at its
    // full depth, which moves the same clock by at most a semitone.
    let routes: [(&str, usize, f32, LfoShape, f32, f32); 7] = [
        ("wobble-full", usize::MAX, 0.0, LfoShape::Sine, 0.5, 1.0),
        ("size-5-sine", target::SIZE, 0.05, LfoShape::Sine, 0.5, 0.0),
        ("size-20-sine", target::SIZE, 0.20, LfoShape::Sine, 0.5, 0.0),
        (
            "size-20-sh2",
            target::SIZE,
            0.20,
            LfoShape::SampleAndHold,
            2.0,
            0.0,
        ),
        (
            "ratio-20-sine",
            target::RATIO,
            0.20,
            LfoShape::Sine,
            0.5,
            0.0,
        ),
        (
            "decay-50-sine",
            target::DECAY,
            0.50,
            LfoShape::Sine,
            0.5,
            0.0,
        ),
        (
            "couple-50-sine",
            target::COUPLE,
            0.50,
            LfoShape::Sine,
            0.5,
            0.0,
        ),
    ];
    for (name, t, amount, shape, rate_hz, wobble) in routes {
        for (sid, _, dry) in &stim {
            let mut routing = Routing::new();
            if t != usize::MAX {
                routing.present[t][source::LFO1] = true;
                routing.amounts[t][source::LFO1] = amount;
            }
            let c = Controls {
                mix: 1.0,
                wobble,
                lfo: [
                    LfoControls { rate_hz, shape },
                    LfoControls {
                        rate_hz: 0.13,
                        shape: LfoShape::Sine,
                    },
                ],
                routing,
                ..Controls::default()
            };
            let mut r = room(Shape::default(), &c, false);
            let (l, rr) = render(&mut r, dry, samples(4.0), |_, _| {});
            write_wav(
                &root.join(name).join("renders").join(format!("{sid}.wav")),
                &[&l, &rr],
            );
            let a = samples(0.3);
            let b = samples(2.5).min(l.len());
            let x: Vec<f32> = (a..b).map(|i| 0.5 * (l[i] + rr[i])).collect();
            let rms = (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
            let d1: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
            let d2: Vec<f32> = d1.windows(2).map(|w| w[1] - w[0]).collect();
            let e = |v: &[f32]| {
                10.0 * ((v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).max(1e-20)).log10()
            };
            println!(
                "{name:<14} {sid:>6} {:>8} {:>10.1} {:>10.1} {:>10.1}",
                "noisy",
                20.0 * rms.max(1e-10).log10(),
                e(&d1),
                e(&d2)
            );
        }
    }
}
