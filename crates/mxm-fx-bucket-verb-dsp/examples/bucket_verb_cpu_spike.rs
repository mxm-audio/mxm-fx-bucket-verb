//! What a block costs the room, against the time the block has (P3, Verification 18): a block of `n`
//! frames at `fs` has `n / fs` seconds; anything approaching that is a dropout.
//!
//! The settings are the expensive ones: both lines clocked at the cap (`HOST_CLOCK_MULTIPLE` × the
//! host's rate, Ratio 1 and the smallest Size, so each host sample walks the most bucket-brigade
//! ticks through both lines' filters), every tap open, Wobble moving the clocks every sample, the
//! tracking filters redesigning themselves as they move. 96 kHz, blocks of 64 and 512.
//!
//! **Moving** (P7): the same room with both LFOs routed to all ten targets and the tap motion at
//! full, every route's travel arithmetic running each control period. The clocks stay at the cap:
//! Size's routes push it down into its floor, where the clamp holds it, and Ratio's barely move it
//! off unity.
//!
//! `cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_cpu_spike`; with `STILL=1` the
//! clocks hold still, which tells the tracking filters' redesign from the ticks themselves.

use mxm_fx_bucket_verb_dsp::routing::{SOURCES, TARGETS, target};
use mxm_fx_bucket_verb_dsp::{Controls, FilterMode, LfoShape, Line, Room, Shape, TAPS, TapMotion};
use std::time::Instant;

const FS: f32 = 96_000.0;
const SECONDS: f64 = 10.0;
/// The mean share of the block's time the room may take on one core. **Chosen**, about twice the
/// worst measured on the work machine (2026-11-25: 8.0 % for the 3328 and 4096 chips at the cap,
/// 5.4 % for the 1024, at 96 kHz): at the cap a bucket brigade's cost is its clock, each line walking
/// three and a half ticks through three filters every host sample.
const MEAN_BUDGET: f64 = 0.15;

fn main() {
    let c = Controls {
        size_s: 0.005,
        ratio: 1.0,
        decay_s: 6.0,
        wobble: 1.0,
        wobble_rate_hz: 6.0,
        taps: [[1.0; TAPS]; 2],
        ..Controls::default()
    };
    let mut ok = true;
    let still = std::env::var("STILL").is_ok();
    let c = if still {
        Controls { wobble: 0.0, ..c }
    } else {
        c
    };
    let mut moving = c;
    moving.lfo[0].shape = LfoShape::SampleAndHold;
    moving.lfo[1].shape = LfoShape::SmoothRandom;
    for lfo in moving.lfo.iter_mut() {
        lfo.rate_hz = 20.0;
    }
    for t in 0..TARGETS {
        let amount = match t {
            target::SIZE => -1.0,
            target::RATIO => 0.001,
            _ => 0.5,
        };
        moving.routing.present[t] = [true; SOURCES];
        moving.routing.amounts[t] = [amount, amount];
    }
    moving.motion = TapMotion {
        depth: 1.0,
        rate_hz: 20.0,
        smooth: 0.5,
    };
    for (what, c) in [("room", c), ("moving", moving)] {
        for chip in [Line::S1024, Line::S3328, Line::S4096] {
            for block in [64usize, 512] {
                let mut room = Room::new(
                    FS,
                    Shape {
                        chip,
                        filter: FilterMode::Tracking,
                    },
                    &c,
                );
                room.set_snap(false);
                let mut seed = 0x1234_5678u32;
                let blocks = (SECONDS * FS as f64) as usize / block;
                let budget = block as f64 / FS as f64;
                let (mut worst, mut total) = (0f64, 0f64);
                let mut sink = 0f32;
                for _ in 0..blocks {
                    let start = Instant::now();
                    for _ in 0..block {
                        seed ^= seed << 13;
                        seed ^= seed >> 17;
                        seed ^= seed << 5;
                        let x = (seed as f32 / u32::MAX as f32 - 0.5) * 0.5;
                        let (l, r) = room.process(x, -x, false);
                        sink += l - r;
                    }
                    let share = start.elapsed().as_secs_f64() / budget;
                    worst = worst.max(share);
                    total += share;
                }
                let mean = total / blocks as f64;
                let pass = mean <= MEAN_BUDGET;
                ok &= pass;
                println!(
                    "{what:<6} {} stages, block {block:>3}: mean {:.2} % of the block's time, worst {:.2} %, clock {:.0} Hz  {}  ({sink:.1e})",
                    chip.stages(),
                    mean * 100.0,
                    worst * 100.0,
                    room.readings()[0].clock_hz,
                    if pass { "within budget" } else { "OVER BUDGET" }
                );
            }
        }
    }
    if !ok {
        std::process::exit(1);
    }
}
