//! **P9a's feasibility gate** (ops' `plans/plan-mxm-fx-bucket-verb.md`, P9a): whether a chip
//! allpass (`allpass::ChipAllpass`) ever gains, before any is built into the room.
//!
//! Schroeder's form is non-amplifying only around a contractive linear delay, and the chip is not
//! one: its curve's slope passes one, it adds its floor and resamples at its clock. So every gain the
//! room will use, and a margin past them, is driven on every delay it will use (Dattorro's four
//! input delays, and the loop's from the shortest the host allows to 75 ms), at every Bias end and
//! the centre, both Filters, Drive at 0 and +18 dB, the chip noiseless and with its noise, by
//! an impulse, a loud held chord at −2 dBFS and white noise at −6 dBFS, still and with the gain swept
//! across its travel; and each through the blends the knobs make, 25, 50, 75 and 100 %.
//!
//! **The measure, stated** (the plan's):
//! - **Noiseless**: the output's RMS over the excitation's whole length, its tail included, no
//!   more than the input's times the chip's own small-signal gain (`k`, the chip alone on a 200 Hz
//!   tone at −40 dBFS, at the same clock, Filter and Bias) plus 0.5 dB.
//! - **With its noise**: the same over the excitation; and after it, over the run's last
//!   `FLOOR_WINDOW_S`, starting at least two of the allpass's own T60s after the excitation, the
//!   output no more than 1 dB over the floor the same allpass makes from silence.
//! - Every sample finite and under `BOUND`.
//!
//! `cargo run --release --example bucket_verb_allpass_gate -- <out.tsv>`

#[path = "support/mod.rs"]
mod support;

use mxm_bucket_delay_dsp::Clock;
use mxm_fx_bucket_verb_dsp::FilterMode;
use mxm_fx_bucket_verb_dsp::allpass::{ChipAllpass, diffuser_clock_hz};
use std::fmt::Write as _;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use support::{FS, chord, normalise};

/// Dattorro's input delays, then the loop's: the shortest the host allows at 48 kHz (a diffuser's
/// clock held under 3.5 × its rate), and on to 75 ms, a 250 ms room's fraction.
const DELAYS_MS: [f64; 9] = [4.8, 3.6, 12.7, 9.3, 3.0, 8.0, 20.0, 40.0, 75.0];
/// Dattorro's input gains, his decay diffusion in both signs, and a margin past them.
const GAINS: [f32; 6] = [0.625, 0.75, 0.7, -0.7, 0.85, -0.85];
const SHARES: [f32; 4] = [0.25, 0.5, 0.75, 1.0];
const BIASES: [f32; 3] = [-1.0, 0.0, 1.0];
const FILTERS: [FilterMode; 2] = [FilterMode::Tracking, FilterMode::Fixed];
/// Drive at 0 dB and at its +18 dB, the brief's maximum (`travel::DRIVE_DB`).
const DRIVES: [f32; 2] = [1.0, 7.943];
const EXCITE_S: f64 = 1.0;
const FLOOR_WINDOW_S: f64 = 0.5;
const NOISELESS_MARGIN_DB: f64 = 0.5;
const FLOOR_MARGIN_DB: f64 = 1.0;
const BOUND: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
enum Stimulus {
    Impulse,
    Chord,
    Noise,
    ChordSwept,
    NoiseSwept,
}

const STIMULI: [Stimulus; 5] = [
    Stimulus::Impulse,
    Stimulus::Chord,
    Stimulus::Noise,
    Stimulus::ChordSwept,
    Stimulus::NoiseSwept,
];

#[derive(Clone, Copy)]
struct Case {
    delay_ms: f64,
    g: f32,
    bias: f32,
    filter: FilterMode,
    drive: f32,
    noisy: bool,
    stimulus: Stimulus,
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn db(x: f64) -> f64 {
    20.0 * x.max(1e-30).log10()
}

/// The allpass's own T60: its echoes fall by `g` every delay.
fn t60_s(delay_ms: f64, g: f32) -> f64 {
    3.0 * delay_ms * 1e-3 / -(g.abs() as f64).log10()
}

fn excitation(stimulus: Stimulus, chord: &[f32]) -> Vec<f32> {
    let n = (EXCITE_S * FS as f64) as usize;
    let mut rng = mxm_rng::Xorshift32::new(0x5eed_0001);
    match stimulus {
        Stimulus::Impulse => {
            let mut x = vec![0f32; 1];
            x[0] = 0.5;
            x
        }
        Stimulus::Chord | Stimulus::ChordSwept => chord[..n].to_vec(),
        Stimulus::Noise | Stimulus::NoiseSwept => (0..n).map(|_| 0.5 * rng.bipolar_f32()).collect(),
    }
}

/// The run: the allpass path alone (the blends are made from it), and the input, padded with the
/// tail.
fn run(case: Case, x: &[f32], total: usize) -> Vec<f32> {
    let mut ap = ChipAllpass::new(0x00a1_1a55, case.filter, FS as f32);
    ap.set_bias(case.bias);
    if !case.noisy {
        ap.chip_mut().silence_noise();
    }
    let clock = Clock::from_hz(diffuser_clock_hz(case.delay_ms * 1e-3, FS as f32));
    let dt = 1.0 / FS as f64;
    let swept = matches!(case.stimulus, Stimulus::ChordSwept | Stimulus::NoiseSwept);
    let sweep_n = (0.5 * FS as f64) as usize;
    (0..total)
        .map(|i| {
            let input = x.get(i).copied().unwrap_or(0.0);
            // Swept: the gain rises and falls across its travel every half second of the
            // excitation, then holds.
            let g = if swept && i < x.len() {
                let phase = (i % sweep_n) as f32 / sweep_n as f32;
                case.g * 0.5 * (1.0 - (std::f32::consts::TAU * phase).cos())
            } else {
                case.g
            };
            ap.process(input * case.drive, g, clock, dt) / case.drive
        })
        .collect()
}

/// The chip alone (the allpass at zero gain is the chip's delay): its passband gain on a 200 Hz
/// tone at −40 dBFS, noiseless.
fn chip_gain(delay_ms: f64, bias: f32, filter: FilterMode) -> f64 {
    let mut ap = ChipAllpass::new(0x00a1_1a55, filter, FS as f32);
    ap.set_bias(bias);
    ap.chip_mut().silence_noise();
    let clock = Clock::from_hz(diffuser_clock_hz(delay_ms * 1e-3, FS as f32));
    let n = FS as usize;
    let x: Vec<f32> = (0..n)
        .map(|i| 0.01 * (std::f64::consts::TAU * 200.0 * i as f64 / FS as f64).sin() as f32)
        .collect();
    let y: Vec<f32> = x
        .iter()
        .map(|&v| ap.process(v, 0.0, clock, 1.0 / FS as f64))
        .collect();
    rms(&y[n / 2..]) / rms(&x[n / 2..])
}

struct Row {
    case: Case,
    share: f32,
    k: f64,
    ratio_db: f64,
    limit_db: f64,
    peak: f32,
    tail_db: f64,
    floor_db: f64,
    pass: bool,
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "tools/data/allpass-gate.tsv".into());
    let chord = normalise(chord(), 10f32.powf(-2.0 / 20.0));
    let mut cases = Vec::new();
    for &delay_ms in &DELAYS_MS {
        for &g in &GAINS {
            for &bias in &BIASES {
                for &filter in &FILTERS {
                    for &drive in &DRIVES {
                        for noisy in [false, true] {
                            for &stimulus in &STIMULI {
                                cases.push(Case {
                                    delay_ms,
                                    g,
                                    bias,
                                    filter,
                                    drive,
                                    noisy,
                                    stimulus,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&case) = cases.get(i) else { break };
                    let x = excitation(case.stimulus, &chord);
                    let tail_s = (2.0 * t60_s(case.delay_ms, case.g)).max(1.5) + FLOOR_WINDOW_S;
                    let total = x.len() + (tail_s * FS as f64) as usize;
                    let ap = run(case, &x, total);
                    let k = chip_gain(case.delay_ms, case.bias, case.filter);
                    // The floor the same allpass makes from silence, over the same last window.
                    let window = (FLOOR_WINDOW_S * FS as f64) as usize;
                    let floor = if case.noisy {
                        let silent = run(case, &[], total);
                        rms(&silent[total - window..])
                    } else {
                        0.0
                    };
                    let mut local = Vec::new();
                    for &share in &SHARES {
                        let y: Vec<f32> = (0..total)
                            .map(|n| {
                                let dry = x.get(n).copied().unwrap_or(0.0);
                                (1.0 - share) * dry + share * ap[n]
                            })
                            .collect();
                        let peak = y.iter().fold(0f32, |m, v| {
                            if v.is_finite() {
                                m.max(v.abs())
                            } else {
                                f32::INFINITY
                            }
                        });
                        // Noiseless: over everything; with its noise, over the excitation alone.
                        let span = if case.noisy { x.len() } else { total };
                        let mut padded = x.clone();
                        padded.resize(span.max(x.len()), 0.0);
                        let input_rms = rms(&padded[..span]);
                        let ratio_db = db(rms(&y[..span]) / input_rms);
                        let limit_db = db(k.max(1e-9)) + NOISELESS_MARGIN_DB;
                        let (tail_db, floor_db) = if case.noisy {
                            (db(rms(&y[total - window..])), db(share as f64 * floor))
                        } else {
                            (f64::NAN, f64::NAN)
                        };
                        // An impulse's RMS over its one sample is no measure: it is judged by
                        // its energy over the whole run, noiseless, and by its tail with noise.
                        let level_ok = if case.noisy && matches!(case.stimulus, Stimulus::Impulse) {
                            true
                        } else {
                            ratio_db <= limit_db
                        };
                        let tail_ok = !case.noisy || tail_db <= floor_db + FLOOR_MARGIN_DB;
                        local.push(Row {
                            case,
                            share,
                            k,
                            ratio_db,
                            limit_db,
                            peak,
                            tail_db,
                            floor_db,
                            pass: level_ok && tail_ok && peak < BOUND,
                        });
                    }
                    rows.lock().unwrap().extend(local);
                }
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by(|a, b| {
        (a.case.delay_ms, a.case.g)
            .partial_cmp(&(b.case.delay_ms, b.case.g))
            .unwrap()
    });

    let mut tsv = String::from(
        "delay_ms\tg\tbias\tfilter\tdrive\tnoise\tstimulus\tshare\tk_db\tratio_db\tlimit_db\tpeak\ttail_db\tfloor_db\tpass\n",
    );
    for r in &rows {
        let c = r.case;
        writeln!(
            tsv,
            "{}\t{}\t{}\t{:?}\t{}\t{}\t{:?}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.2}\t{:.2}\t{}",
            c.delay_ms,
            c.g,
            c.bias,
            c.filter,
            c.drive,
            c.noisy,
            c.stimulus,
            r.share,
            db(r.k),
            r.ratio_db,
            r.limit_db,
            r.peak,
            r.tail_db,
            r.floor_db,
            r.pass
        )
        .unwrap();
    }
    if let Some(dir) = std::path::Path::new(&out).parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::write(&out, tsv).unwrap();

    // The summary: per gain, the worst margin to each measure, and every failing row.
    println!(
        "P9a gate: {} runs, {} rows -> {out}",
        cases.len(),
        rows.len()
    );
    for &g in &GAINS {
        let of_g: Vec<&Row> = rows.iter().filter(|r| r.case.g == g).collect();
        let level = of_g
            .iter()
            .filter(|r| !(r.case.noisy && matches!(r.case.stimulus, Stimulus::Impulse)))
            .map(|r| r.ratio_db - r.limit_db)
            .fold(f64::NEG_INFINITY, f64::max);
        let tail = of_g
            .iter()
            .filter(|r| r.case.noisy)
            .map(|r| r.tail_db - r.floor_db)
            .fold(f64::NEG_INFINITY, f64::max);
        let peak = of_g.iter().map(|r| r.peak).fold(0f32, f32::max);
        let failed = of_g.iter().filter(|r| !r.pass).count();
        println!(
            "g {g:+.3}: worst level {level:+.2} dB to its limit, worst tail {tail:+.2} dB over the floor, peak {peak:.3}, {failed} of {} failing",
            of_g.len()
        );
    }
    let failing: Vec<&Row> = rows.iter().filter(|r| !r.pass).collect();
    for r in failing.iter().take(40) {
        let c = r.case;
        println!(
            "  FAIL {} ms g {} bias {} {:?} drive {} noise {} {:?} share {}: {:+.2} dB (limit {:+.2}), tail {:.1} over floor {:.1}, peak {:.3}",
            c.delay_ms,
            c.g,
            c.bias,
            c.filter,
            c.drive,
            c.noisy,
            c.stimulus,
            r.share,
            r.ratio_db,
            r.limit_db,
            r.tail_db,
            r.floor_db,
            r.peak
        );
    }
    if failing.len() > 40 {
        println!("  … {} more in the TSV", failing.len() - 40);
    }
}
