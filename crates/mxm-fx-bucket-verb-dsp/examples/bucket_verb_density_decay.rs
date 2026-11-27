//! **P9c's decay law** (ops' `plans/plan-mxm-fx-bucket-verb.md`, P9c): whether Decay is still the
//! room's T60 with the loop allpasses in it, read as Verification 3 reads it (the 500 Hz octave's
//! T30, `classic-verb-fit`'s `analyse_with_method(…, Uncompensated)`, the noiseless twin), at
//! Density 0, 50 and 100 %, across Size, Ratio, Couple and Decay, with the clamped delays in force.
//!
//! An allpass delays each frequency by its own amount, and its blend with the direct path changes
//! the loop's magnitude too, so no one delay keeps every mode's T60: the law is fitted, not derived.
//!
//! `cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_density_decay [fit] > out.tsv`
//! (`fit`: every share on the grid the law is fitted on, for `tools/fit_density_decay.py`).

#[path = "support/mod.rs"]
mod support;

use mxm_classic_verb_fit::{BandReading, DecayMethod, analyse_with_method};
use mxm_fx_bucket_verb_dsp::{Controls, LineReading, PHI, Shape};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use support::*;

/// Verification 3's tolerance.
const TOL: f64 = 0.10;
const DENSITIES: [f32; 8] = [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 1.0];

/// The 500 Hz octave's T30, the longest T30 over Decay of the bands inside the line's bandwidth
/// (Verification 3 holds each band under 1.1 × Decay), and the lines' readings: what the gain was set from, whatever law is in force.
fn t30_500(c: &Controls) -> (Option<f64>, f64, [LineReading; 2]) {
    let c = Controls { mix: 1.0, ..*c };
    let mut r = room(Shape::default(), &c, true);
    let (l, rr) = render(&mut r, &[0.5], samples(1.5 * c.decay_s + 1.0), |_, _| {});
    let readings = r.readings();
    let mut d = Rng(0xd17e);
    let l: Vec<f32> = l.iter().map(|v| v + 1e-7 * d.next()).collect();
    let rr: Vec<f32> = rr.iter().map(|v| v + 1e-7 * d.next()).collect();
    let Ok(a) = analyse_with_method(&[&l, &rr], FS as f32, DecayMethod::Uncompensated) else {
        return (None, f64::NAN, readings);
    };
    let t30 = |b: &mxm_classic_verb_fit::Band| match &b.reading {
        BandReading::Measured(m) => m.t30_s.map(|t| t as f64),
        _ => None,
    };
    // Inside the slower line's bandwidth (0.3 × its clock): above it a band holds the dither alone.
    let slowest = readings.iter().map(|x| x.clock_hz).fold(f64::MAX, f64::min);
    let longest = a
        .bands
        .iter()
        .filter(|b| (b.centre_hz as f64) * 2f64.sqrt() < 0.3 * slowest)
        .filter_map(t30)
        .fold(0.0f64, f64::max)
        / c.decay_s;
    let mid = a
        .bands
        .iter()
        .find(|b| (b.centre_hz - 500.0).abs() < 1.0)
        .and_then(t30);
    (mid, longest, readings)
}

fn main() {
    let init = Controls::default();
    let mut cases = Vec::new();
    let fit = std::env::args().nth(1).as_deref() == Some("fit");
    // `fit`: the grid the law is fitted on, every share, Diffusion 0 (it sits outside the loop).
    let (densities, diffusions, decays): (&[f32], &[f32], &[f64]) = if fit {
        (&DENSITIES, &[0.0], &[2.0, 6.0])
    } else {
        (&[0.0, 0.5, 1.0], &[0.0, 1.0], &[0.5, 2.0, 6.0])
    };
    let sizes: &[f64] = if fit {
        &[0.025, 0.050, 0.100, 0.150, 0.250]
    } else {
        &[0.025, 0.050, 0.150, 0.250]
    };
    for &density in densities {
        for &diffusion in diffusions {
            for &size_s in sizes {
                for ratio in [1.0, PHI, 3.0] {
                    for couple in [0.0, 0.5, 1.0] {
                        for &decay_s in decays {
                            cases.push(Controls {
                                density,
                                diffusion,
                                size_s,
                                ratio,
                                couple,
                                decay_s,
                                ..init
                            });
                        }
                    }
                }
            }
        }
    }
    let next = AtomicUsize::new(0);
    let out = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(c) = cases.get(i) else { break };
                    let t = t30_500(c);
                    out.lock().unwrap().push((i, t));
                }
            });
        }
    });
    let mut out = out.into_inner().unwrap();
    out.sort_by_key(|(i, _)| *i);
    println!(
        "density\tdiffusion\tsize_ms\tratio\tcouple\tdecay_s\tt30_s\tratio_to_decay\tlongest_band\tline_a\tline_b\tallpass_a\tallpass_b\tset_a\tset_b\theld"
    );
    let mut worst: [(f64, String); 8] = Default::default();
    let mut misses = [0usize; 8];
    for (i, (t, longest, rd)) in &out {
        let c = cases[*i];
        let k = DENSITIES.iter().position(|d| *d == c.density).unwrap();
        let (r, text) = match t {
            Some(t) => (t / c.decay_s, format!("{t:.3}")),
            None => (f64::NAN, "none".into()),
        };
        println!(
            "{}\t{}\t{:.0}\t{:.3}\t{}\t{}\t{text}\t{r:.3}\t{longest:.3}\t{:.6e}\t{:.6e}\t{:.6e}\t{:.6e}\t{:.6e}\t{:.6e}\t{}",
            c.density,
            c.diffusion,
            c.size_s * 1e3,
            c.ratio,
            c.couple,
            c.decay_s,
            rd[0].line_s,
            rd[1].line_s,
            rd[0].allpass_s,
            rd[1].allpass_s,
            rd[0].loop_s,
            rd[1].loop_s,
            rd[0].held || rd[1].held
        );
        let off = (r - 1.0).abs();
        // A case with no reading (`NaN`) is a miss too.
        if off.is_nan() || off > TOL {
            misses[k] += 1;
        }
        if off.is_nan() || off > worst[k].0 {
            worst[k] = (
                if off.is_nan() { f64::INFINITY } else { off },
                format!(
                    "size {:.0} ms ratio {:.3} couple {} decay {} diffusion {}: {r:.3}",
                    c.size_s * 1e3,
                    c.ratio,
                    c.couple,
                    c.decay_s,
                    c.diffusion
                ),
            );
        }
    }
    let per = out.len() / densities.len();
    for (k, d) in DENSITIES.iter().enumerate() {
        if !densities.contains(d) {
            continue;
        }
        eprintln!(
            "Density {:.0} %: {} of {} outside ±{:.0} %; worst {}",
            d * 100.0,
            misses[k],
            per,
            TOL * 100.0,
            worst[k].1
        );
    }
}
