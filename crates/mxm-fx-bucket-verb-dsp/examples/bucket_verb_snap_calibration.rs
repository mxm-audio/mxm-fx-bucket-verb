//! P1's snap calibration (ops' `plans/plan-mxm-fx-bucket-verb.md`, *Noise, and doing nothing*,
//! answer 1): the K in the snap's wait, `K · T_max + lap_max + SNAP_HOLD_S`, measured with headroom
//! against the floor at each case's own settings. This example is K's harness; P3 pins its result.
//!
//! Each case is rendered twice with the same automation: excited with the chips' noise off (the
//! signal left behind) and idle with it on (the floor at those settings). Both are read as 50 ms
//! windowed RMS; a case's K is the smallest multiple of `T_max` (the largest Decay its quiet saw)
//! from which the residual stays 10 dB under the floor to the end, less the lap and the hold. K is
//! the largest case's, times 1.25.
//!
//! **P7's cases** (`lfo-*`, the plan's P7c): 20 Hz Square and Sample and hold LFOs on Size and Decay
//! after the glide, each and both, with the tap motion at full, at Init's room and at the ladder's
//! taps. `T_max` is then the longest Decay the routes can reach, which is what the room's snap waits
//! for.
//!
//! **P9's cases** (`shares-*`): the diffusers in the room, Diffusion and Density each alone and
//! together, at the bank's room, the ladder's taps and a long Size, and both moved by 20 Hz LFOs.
//! The lap is the room's own, a loop allpass's delay in it.
//!
//! `cargo run --release --example bucket_verb_snap_calibration -- <out.tsv> [p9]` (`p9`: P9's cases alone)

#[path = "support/mod.rs"]
mod support;

use mxm_fx_bucket_verb_dsp::routing::{source, target};
use mxm_fx_bucket_verb_dsp::{
    Controls, FilterMode, LfoShape, Line, Shape, Sign, TAPS, TapMotion, travel,
};
use std::fmt::Write as _;
use support::*;

const DRIVE_MAX: f32 = 8.0;
const MARGIN_DB: f64 = 10.0;
const HEADROOM: f64 = 1.25;
/// The delay's hold before a snap (`mxm-bucket-delay-dsp`'s `unit::SNAP_HOLD_S`).
const SNAP_HOLD_S: f64 = 0.05;
const LADDER: [f32; TAPS] = [1.0, 0.909, 0.834, 0.769, 0.714, 0.667];

#[derive(Clone, Copy, Debug)]
enum Auto {
    None,
    Size,
    Ratio,
    Couple,
    Decay,
    Drive,
    /// Line B's faders taken all the way down at the stop and back a second later.
    Faders,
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

/// `base` with `sources` at 20 Hz, LFO 1 a square and LFO 2 a sample and hold, each on Size and on
/// Decay at full, and the tap motion at full and fast.
fn moving(base: Controls, sources: &[usize]) -> Controls {
    let mut c = base;
    c.lfo[source::LFO1].shape = LfoShape::Square;
    c.lfo[source::LFO2].shape = LfoShape::SampleAndHold;
    for &s in sources {
        c.lfo[s].rate_hz = 20.0;
        for t in [target::SIZE, target::DECAY] {
            c.routing.present[t][s] = true;
            c.routing.amounts[t][s] = 1.0;
        }
    }
    c.motion = TapMotion {
        depth: 1.0,
        rate_hz: 20.0,
        smooth: 0.0,
    };
    c
}

fn tri(i: usize, period: f64) -> f64 {
    let p = (i as f64 / FS as f64 / period).fract();
    1.0 - (2.0 * p - 1.0).abs()
}

fn lerp_log(a: f64, b: f64, t: f64) -> f64 {
    (a.ln() + (b.ln() - a.ln()) * t).exp()
}

fn apply(auto: Auto, base: &Controls, i: usize, stop: usize) -> Controls {
    let t = tri(i, 5.0);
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
            decay_s: lerp_log(0.3, 20.0, t),
            ..*base
        },
        Auto::Drive => Controls {
            drive: lerp_log(1.0, DRIVE_MAX as f64, t) as f32,
            ..*base
        },
        Auto::Faders => {
            let mut c = *base;
            if i >= stop && i < stop + FS as usize {
                c.taps[1] = [0.0; TAPS];
            }
            c
        }
    }
}

fn cases() -> Vec<Case> {
    let base = Controls {
        drive: DRIVE_MAX,
        mix: 1.0,
        ..Controls::default()
    };
    let s0 = Shape::default();
    let mut out = Vec::new();
    let mut push = |id: &str, shape: Shape, c: Controls, auto: Auto| {
        out.push(Case {
            id: id.into(),
            shape,
            c,
            auto,
        })
    };
    push("init", s0, base, Auto::None);
    push(
        "chip-1024",
        Shape {
            chip: Line::S1024,
            ..s0
        },
        base,
        Auto::None,
    );
    push(
        "chip-4096",
        Shape {
            chip: Line::S4096,
            ..s0
        },
        base,
        Auto::None,
    );
    push(
        "filter-fixed",
        Shape {
            filter: FilterMode::Fixed,
            ..s0
        },
        base,
        Auto::None,
    );
    push(
        "sign-plus",
        s0,
        Controls {
            sign: Sign::Plus,
            ..base
        },
        Auto::None,
    );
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
        ("ratio-1", Controls { ratio: 1.0, ..base }),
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
            "decay-0.3",
            Controls {
                decay_s: 0.3,
                ..base
            },
        ),
        (
            "decay-20",
            Controls {
                decay_s: 20.0,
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
            "taps-ladder",
            Controls {
                taps: [LADDER, LADDER],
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
        (
            "wobble-max",
            Controls {
                wobble: 1.0,
                wobble_rate_hz: 7.0,
                ..base
            },
        ),
    ] {
        push(id, s0, c, Auto::None);
    }
    for (id, auto) in [
        ("auto-size", Auto::Size),
        ("auto-ratio", Auto::Ratio),
        ("auto-couple", Auto::Couple),
        ("auto-decay", Auto::Decay),
        ("auto-drive", Auto::Drive),
        ("faders-down-and-back", Auto::Faders),
    ] {
        push(
            id,
            s0,
            Controls {
                taps: [LADDER, LADDER],
                ..base
            },
            auto,
        );
    }
    // P9: the diffusers in the room.
    for (id, diffusion, density) in [
        ("shares-100-0", 1.0, 0.0),
        ("shares-0-100", 0.0, 1.0),
        ("shares-50-50", 0.5, 0.5),
        ("shares-100-100", 1.0, 1.0),
    ] {
        let c = Controls {
            diffusion,
            density,
            ..base
        };
        push(id, s0, c, Auto::None);
        push(
            &format!("{id}-ladder"),
            s0,
            Controls {
                taps: [LADDER, LADDER],
                ..c
            },
            Auto::None,
        );
        push(
            &format!("{id}-200ms"),
            s0,
            Controls { size_s: 0.2, ..c },
            Auto::None,
        );
    }
    {
        let mut c = Controls {
            diffusion: 0.5,
            density: 0.5,
            ..base
        };
        c.lfo[source::LFO1].shape = LfoShape::Square;
        c.lfo[source::LFO2].shape = LfoShape::SampleAndHold;
        for s in [source::LFO1, source::LFO2] {
            c.lfo[s].rate_hz = 20.0;
            for t in [target::DIFFUSION, target::DENSITY] {
                c.routing.present[t][s] = true;
                c.routing.amounts[t][s] = 1.0;
            }
        }
        push("shares-lfo", s0, c, Auto::None);
    }
    // P7c: the movement at its most violent.
    let ladder = Controls {
        taps: [LADDER, LADDER],
        ..base
    };
    for (id, sources) in [
        ("lfo-square", &[source::LFO1][..]),
        ("lfo-sample-and-hold", &[source::LFO2][..]),
        ("lfo-both", &[source::LFO1, source::LFO2][..]),
    ] {
        push(id, s0, moving(base, sources), Auto::None);
        push(
            &format!("{id}-ladder"),
            s0,
            moving(ladder, sources),
            Auto::None,
        );
    }
    out
}

/// One case and excitation: its K, or why there is none.
fn run(case: &Case, excitation: &str) -> (String, Option<f64>) {
    let n_ex = samples(if excitation == "burst" { 0.2 } else { 10.0 });
    let mut rng = Rng(0x0ca1_1b8a);
    let input: Vec<f32> = match excitation {
        "tone" => (0..n_ex)
            .map(|i| (std::f64::consts::TAU * 40.0 * i as f64 / FS as f64).sin() as f32)
            .collect(),
        _ => (0..n_ex).map(|_| rng.next()).collect(),
    };
    let decay_cap = match case.auto {
        Auto::Decay => 20.0,
        _ => decay_reach(&case.c),
    };
    let tail = samples(2.2 * decay_cap + 2.0);

    let mut t_max: f64 = 0.0;
    let mut lap_max: f64 = 0.0;
    let mut twin = room(case.shape, &case.c, true);
    twin.set_snap(false);
    let (l, r) = render(&mut twin, &input, tail, |i, room| {
        let c = apply(case.auto, &case.c, i, n_ex);
        room.set_controls(&c);
        if i >= n_ex {
            t_max = t_max.max(decay_reach(&c));
            let rd = room.readings();
            let lap = |x: &mxm_fx_bucket_verb_dsp::LineReading| x.line_s + x.allpass_s;
            lap_max = lap_max.max(lap(&rd[0]).max(lap(&rd[1])));
        }
    });
    let mut idle = room(case.shape, &case.c, false);
    idle.set_snap(false);
    let silence = vec![0f32; input.len()];
    let (fl, fr) = render(&mut idle, &silence, tail, |i, room| {
        room.set_controls(&apply(case.auto, &case.c, i, n_ex))
    });

    let hop = samples(0.010);
    let res = envelope_db(&l, &r, samples(0.050), hop);
    let floor = envelope_db(&fl, &fr, samples(0.050), hop);
    let stop = n_ex / hop;
    // The floor's own fluctuation is part of it: compare with its running median over half a second.
    let smooth: Vec<f64> = (0..floor.len())
        .map(|k| {
            let mut w: Vec<f64> = floor[k.saturating_sub(25)..(k + 25).min(floor.len())].to_vec();
            w.sort_by(f64::total_cmp);
            w[w.len() / 2]
        })
        .collect();
    // The earliest hop from which the residual stays under the floor by the margin, to the end.
    let mut from = None;
    for k in (stop..res.len()).rev() {
        if res[k] > smooth[k] - MARGIN_DB {
            break;
        }
        from = Some(k);
    }
    let floor_db = smooth[smooth.len() - 50..].iter().sum::<f64>() / 50.0;
    match from {
        Some(k) if k + 1 < res.len() => {
            let t = (k - stop) as f64 * hop as f64 / FS as f64;
            let kk = ((t - lap_max - SNAP_HOLD_S) / t_max).max(0.0);
            (
                format!(
                    "{}\t{}\t{:.1}\t{:.2}\t{:.2}\t{:.1}\t{:.3}",
                    case.id,
                    excitation,
                    floor_db,
                    t,
                    t_max,
                    lap_max * 1e3,
                    kk
                ),
                Some(kk),
            )
        }
        _ => (
            format!(
                "{}\t{}\t{:.1}\tnot reached\t{:.2}\t{:.1}\t—",
                case.id,
                excitation,
                floor_db,
                t_max,
                lap_max * 1e3
            ),
            None,
        ),
    }
}

fn main() {
    let out = std::env::args()
        .nth(1)
        .expect("usage: bucket_verb_snap_calibration <out.tsv>");
    let p9 = std::env::args().nth(2).as_deref() == Some("p9");
    let all: Vec<Case> = cases()
        .into_iter()
        .filter(|c| !p9 || c.id.starts_with("shares-"))
        .collect();
    let work: Vec<_> = all
        .iter()
        .flat_map(|c| ["burst", "noise", "tone"].into_iter().map(move |e| (c, e)))
        .collect();
    let mut rows = Vec::new();
    std::thread::scope(|scope| {
        let jobs: Vec<_> = work
            .chunks(6)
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
        "case\texcitation\tfloor dB\tresidual under floor from s\tT_max s\tlap_max ms\tK\n",
    );
    for (line, _) in &rows {
        let _ = writeln!(table, "{line}");
    }
    let worst = rows
        .iter()
        .filter_map(|(l, k)| k.map(|k| (k, l.split('\t').next().unwrap_or("").to_string())))
        .fold((0.0, String::new()), |m, x| if x.0 > m.0 { x } else { m });
    let missing = rows.iter().filter(|(_, k)| k.is_none()).count();
    let _ = writeln!(
        table,
        "# largest K {:.3} ({}); K = {:.3} with the 1.25 headroom; {} cases never reached the floor",
        worst.0,
        worst.1,
        worst.0 * HEADROOM,
        missing
    );
    std::fs::write(&out, &table).unwrap();
    print!("{table}");
}
