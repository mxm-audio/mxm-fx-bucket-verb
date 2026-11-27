//! P1's stability cases (ops' `plans/plan-mxm-fx-bucket-verb.md`, *Stability is established, not
//! assumed*): ten seconds of full-scale noise or a 40 Hz tone at Drive's and Decay's maximum, then
//! silence, across every switch and the ends of the continuous controls, still and automated. There
//! is no snap in P1, and the renders are the noiseless twins, so what is measured is the signal's own
//! decay.
//!
//! A case passes when its wet falls through 60 dB at no less than the T60 law's rate (its fitted T60
//! within `TOL` of the largest Decay the quiet saw, the longest its routes can reach where an LFO
//! moves Decay) and its DC stays under `DC_MAX`.
//!
//! **P7's cases** (`lfo-*`): both LFOs at the ends of their amounts on Decay, Size and Couple, each
//! alone and all three at once, fast (a 20 Hz square and sample and hold, the shapes that jump) and
//! slow (0.02 Hz sine and smooth random, the bottom of the LFOs' range), on the same loudest room.
//!
//! **P9's cases** (`diffusion-*`, `density-*`, `shares-*`): the room with its diffusers in it, on
//! every chip at the smallest, the bank's and a long Size, Diffusion and Density each alone at full
//! and together at 25, 50, 75 and 100 %; both swept across their travel, crossing their bypass at
//! zero while the room is excited and while it rings; and both LFO-routed, fast and slow, from zero
//! and from half.
//!
//! `cargo run --release --example bucket_verb_stability -- <out.tsv> [p9]` (`p9`: P9's cases alone)

#[path = "support/mod.rs"]
mod support;

use mxm_fx_bucket_verb_dsp::routing::{source, target};
use mxm_fx_bucket_verb_dsp::{
    Controls, FilterMode, LfoShape, Line, Room, Shape, Sign, TAPS, travel,
};
use std::fmt::Write as _;
use support::*;

/// Provisional maxima the brief will fix: a 20 s Decay, Drive at +18 dB.
const DECAY_MAX_S: f64 = 20.0;
const DRIVE_MAX: f32 = 8.0;
/// Verification 3's tolerance.
const TOL: f64 = 0.10;
/// The DC bound, full scale.
const DC_MAX: f64 = 0.01;
const EXCITE_S: f64 = 10.0;
const LADDER: [f32; TAPS] = [1.0, 0.909, 0.834, 0.769, 0.714, 0.667];

#[derive(Clone, Copy, Debug)]
enum Auto {
    None,
    Size,
    Ratio,
    Couple,
    Decay,
    Drive,
    /// Diffusion and Density together, nought to one and back.
    Shares,
}

struct Case {
    id: String,
    shape: Shape,
    c: Controls,
    auto: Auto,
}

/// The longest Decay `c`'s routes can reach from its knob: the knob where nothing routes it.
fn decay_reach(c: &Controls) -> f64 {
    if c.routing.routed(target::DECAY) {
        let reach =
            travel::of(target::DECAY).moved(c.decay_s as f32, c.routing.swing(target::DECAY));
        c.decay_s.max(reach as f64)
    } else {
        c.decay_s
    }
}

/// `base` with both LFOs at the ends of their amounts, +100 % and −100 %, on each of `targets`, at
/// their fastest or slowest.
fn lfos(base: Controls, targets: &[usize], fast: bool) -> Controls {
    let mut c = base;
    let (rate, shapes) = if fast {
        (20.0, [LfoShape::Square, LfoShape::SampleAndHold])
    } else {
        (0.02, [LfoShape::Sine, LfoShape::SmoothRandom])
    };
    for (s, shape) in [source::LFO1, source::LFO2].into_iter().zip(shapes) {
        c.lfo[s].rate_hz = rate;
        c.lfo[s].shape = shape;
    }
    for &t in targets {
        c.routing.present[t] = [true, true];
        c.routing.amounts[t] = [1.0, -1.0];
    }
    c
}

/// A slow triangle, 0..1..0 over `period` seconds.
fn tri(i: usize, period: f64) -> f64 {
    let p = (i as f64 / FS as f64 / period).fract();
    1.0 - (2.0 * p - 1.0).abs()
}

fn lerp_log(a: f64, b: f64, t: f64) -> f64 {
    (a.ln() + (b.ln() - a.ln()) * t).exp()
}

fn apply(auto: Auto, base: &Controls, i: usize) -> Controls {
    let t = tri(i, 7.0);
    match auto {
        Auto::None => *base,
        Auto::Size => Controls {
            size_s: lerp_log(0.008, 0.2, t),
            ..*base
        },
        Auto::Ratio => Controls {
            ratio: lerp_log(0.5, 4.0, t),
            ..*base
        },
        Auto::Couple => Controls { couple: t, ..*base },
        Auto::Decay => Controls {
            decay_s: lerp_log(0.5, DECAY_MAX_S, t),
            ..*base
        },
        Auto::Drive => Controls {
            drive: lerp_log(1.0, DRIVE_MAX as f64, t) as f32,
            ..*base
        },
        // Out of step, so one path crosses zero while the other is up.
        Auto::Shares => Controls {
            diffusion: t as f32,
            density: tri(i + samples(2.0), 7.0) as f32,
            ..*base
        },
    }
}

/// P9's cases: the diffusers in the room.
fn p9_cases(base: Controls, push: &mut impl FnMut(String, Shape, Controls, Auto)) {
    let s0 = Shape::default();
    for chip in [Line::S1024, Line::S3328, Line::S4096] {
        for size_s in [0.008, 0.050, 0.200] {
            for (diffusion, density) in [(1.0, 0.0), (0.0, 1.0), (0.5, 0.5), (1.0, 1.0)] {
                push(
                    format!(
                        "shares-{}-{:.0}ms-{:.0}-{:.0}",
                        chip.stages(),
                        size_s * 1e3,
                        diffusion * 100.0,
                        density * 100.0
                    ),
                    Shape { chip, ..s0 },
                    Controls {
                        size_s,
                        diffusion,
                        density,
                        ..base
                    },
                    Auto::None,
                );
            }
        }
    }
    for share in [0.25, 0.75] {
        push(
            format!("shares-3328-50ms-{0:.0}-{0:.0}", share * 100.0),
            s0,
            Controls {
                diffusion: share,
                density: share,
                ..base
            },
            Auto::None,
        );
    }
    for size_s in [0.008, 0.050] {
        push(
            format!("shares-auto-{:.0}ms", size_s * 1e3),
            s0,
            Controls { size_s, ..base },
            Auto::Shares,
        );
    }
    let both = [target::DIFFUSION, target::DENSITY];
    for knob in [0.0f32, 0.5] {
        for fast in [true, false] {
            let speed = if fast { "fast" } else { "slow" };
            let c = Controls {
                diffusion: knob,
                density: knob,
                ..base
            };
            push(
                format!("shares-lfo-{:.0}-{speed}", knob * 100.0),
                s0,
                lfos(c, &both, fast),
                Auto::None,
            );
        }
    }
}

fn cases() -> Vec<Case> {
    let base = Controls {
        decay_s: DECAY_MAX_S,
        drive: DRIVE_MAX,
        mix: 1.0,
        taps: [LADDER, LADDER],
        ..Controls::default()
    };
    let s0 = Shape::default();
    let mut out = Vec::new();
    let mut push =
        |id: String, shape: Shape, c: Controls, auto: Auto| out.push(Case { id, shape, c, auto });
    for chip in [Line::S1024, Line::S3328, Line::S4096] {
        for filter in [FilterMode::Tracking, FilterMode::Fixed] {
            for sign in [Sign::Minus, Sign::Plus] {
                let id = format!("{}-{:?}-{:?}", chip.stages(), filter, sign);
                push(
                    id,
                    Shape { chip, filter },
                    Controls { sign, ..base },
                    Auto::None,
                );
            }
        }
    }
    for (id, c) in [
        (
            "size-8ms",
            Controls {
                size_s: 0.008,
                ..base
            },
        ),
        (
            "size-200ms",
            Controls {
                size_s: 0.2,
                ..base
            },
        ),
        ("ratio-0.5", Controls { ratio: 0.5, ..base }),
        ("ratio-4", Controls { ratio: 4.0, ..base }),
        (
            "couple-0",
            Controls {
                couple: 0.0,
                ..base
            },
        ),
        (
            "couple-half",
            Controls {
                couple: 0.5,
                ..base
            },
        ),
        (
            "spread-0",
            Controls {
                spread: 0.0,
                ..base
            },
        ),
        (
            "spread-2",
            Controls {
                spread: 2.0,
                ..base
            },
        ),
        ("bias-minus", Controls { bias: -1.0, ..base }),
        ("bias-plus", Controls { bias: 1.0, ..base }),
        (
            "wobble-max",
            Controls {
                wobble: 1.0,
                wobble_rate_hz: 7.0,
                ..base
            },
        ),
        (
            "taps-all",
            Controls {
                taps: [[1.0; TAPS]; 2],
                ..base
            },
        ),
    ] {
        push(id.into(), s0, c, Auto::None);
    }
    // Where small rooms stop decaying: the size, the filter and the chip, so a clock whose
    // tracking filters sit above the host's Nyquist can be told from the curve's slope.
    for size in [0.008, 0.015, 0.025] {
        for (tag, shape) in [
            ("tracking", s0),
            (
                "fixed",
                Shape {
                    filter: FilterMode::Fixed,
                    ..s0
                },
            ),
            (
                "mn3007",
                Shape {
                    chip: Line::S1024,
                    ..s0
                },
            ),
        ] {
            push(
                format!("small-{}ms-{tag}", size * 1e3),
                shape,
                Controls {
                    size_s: size,
                    ..base
                },
                Auto::None,
            );
        }
    }
    for auto in [
        Auto::Size,
        Auto::Ratio,
        Auto::Couple,
        Auto::Decay,
        Auto::Drive,
    ] {
        push(format!("auto-{auto:?}").to_lowercase(), s0, base, auto);
    }
    p9_cases(base, &mut push);
    // P7: the LFOs at their extremes on Decay, Size and Couple.
    let all = [target::DECAY, target::SIZE, target::COUPLE];
    for (tag, targets) in [
        ("decay", &all[..1]),
        ("size", &all[1..2]),
        ("couple", &all[2..]),
        ("all", &all[..]),
    ] {
        for fast in [true, false] {
            let speed = if fast { "fast" } else { "slow" };
            push(
                format!("lfo-{tag}-{speed}"),
                s0,
                lfos(base, targets, fast),
                Auto::None,
            );
        }
    }
    out
}

struct Outcome {
    line: String,
    pass: bool,
}

fn run(case: &Case, excitation: &str) -> Outcome {
    let n_ex = samples(EXCITE_S);
    let mut rng = Rng(0x5eed_1234);
    let input: Vec<f32> = match excitation {
        "noise" => (0..n_ex).map(|_| rng.next()).collect(),
        _ => (0..n_ex)
            .map(|i| (std::f64::consts::TAU * 40.0 * i as f64 / FS as f64).sin() as f32)
            .collect(),
    };
    let tail = samples((1.0 + TOL) * DECAY_MAX_S * 1.25 + 2.0);
    let mut room: Room = room(case.shape, &case.c, true);
    room.set_snap(false);
    let mut t_max: f64 = 0.0;
    let mut lap_max: f64 = 0.0;
    let (l, r) = render(&mut room, &input, tail, |i, room| {
        let c = apply(case.auto, &case.c, i);
        if !matches!(case.auto, Auto::None) {
            room.set_controls(&c);
        }
        if i >= n_ex {
            t_max = t_max.max(decay_reach(&c));
            let rd = room.readings();
            let lap = |x: &mxm_fx_bucket_verb_dsp::LineReading| x.line_s + x.allpass_s;
            lap_max = lap_max.max(lap(&rd[0]).max(lap(&rd[1])));
        }
    });
    // 50 ms windows every 10 ms, from the stop.
    let hop = samples(0.010);
    let env = envelope_db(&l, &r, samples(0.050), hop);
    let start = n_ex / hop + 5; // 50 ms after the stop: the window is past the excitation
    let l0 = env[start..start + 10]
        .iter()
        .cloned()
        .fold(f64::MIN, f64::max);
    let at = |db: f64| {
        env[start..]
            .iter()
            .position(|v| *v <= l0 + db)
            .map(|k| k as f64 * hop as f64 / FS as f64)
    };
    let fit = match (at(-10.0), at(-50.0)) {
        (Some(a), Some(b)) if b > a => Some(60.0 * (b - a) / 40.0),
        _ => None,
    };
    let reach60 = at(-60.0);
    let dc = {
        let end = n_ex
            + reach60
                .map(|t| (t * FS as f64) as usize)
                .unwrap_or(l.len() - n_ex);
        let s: f64 = l[n_ex..end]
            .iter()
            .zip(&r[n_ex..end])
            .map(|(a, b)| (*a as f64 + *b as f64) / 2.0)
            .sum();
        (s / (end - n_ex).max(1) as f64).abs()
    };
    let limit = (1.0 + TOL) * t_max;
    let pass = fit.is_some_and(|t| t <= limit)
        && reach60.is_some_and(|t| t <= limit + lap_max + 0.5)
        && dc < DC_MAX;
    let line = format!(
        "{}\t{}\t{:.1}\t{}\t{}\t{:.1}\t{:.2e}\t{}",
        case.id,
        excitation,
        l0,
        fit.map(|t| format!("{:.2}", t / t_max))
            .unwrap_or("—".into()),
        reach60
            .map(|t| format!("{t:.1}"))
            .unwrap_or("not reached".into()),
        t_max,
        dc,
        if pass { "pass" } else { "FAIL" }
    );
    Outcome { line, pass }
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("usage: bucket_verb_stability <out.tsv>");
    let p9 = std::env::args().nth(2).as_deref() == Some("p9");
    let all: Vec<Case> = cases()
        .into_iter()
        .filter(|c| !p9 || c.id.starts_with("shares-"))
        .collect();
    let mut rows = Vec::new();
    std::thread::scope(|scope| {
        let jobs: Vec<_> = all
            .iter()
            .flat_map(|c| ["noise", "tone"].into_iter().map(move |e| (c, e)))
            .collect::<Vec<_>>()
            .chunks(8)
            .map(|chunk| {
                let chunk = chunk.to_vec();
                scope.spawn(move || chunk.iter().map(|(c, e)| run(c, e)).collect::<Vec<_>>())
            })
            .collect();
        for j in jobs {
            rows.extend(j.join().unwrap());
        }
    });
    let mut table = String::from(
        "case\texcitation\tlevel at stop dB\tT60 fit / T_max\t-60 dB reached s\tT_max s\tDC\tverdict\n",
    );
    for r in &rows {
        let _ = writeln!(table, "{}", r.line);
    }
    std::fs::write(&out, &table).unwrap();
    print!("{table}");
    let fails = rows.iter().filter(|r| !r.pass).count();
    println!("{} cases, {} failed", rows.len(), fails);
}
