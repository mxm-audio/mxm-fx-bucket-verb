//! The movement (the brief, §12; P7b and P7c of ops' `plans/plan-mxm-fx-bucket-verb.md`): the two
//! LFOs and their routes, and the tap motion, held to what the brief and the plan say of them.
//!
//! What an unrouted, still room renders against P6's is the plugin's bank, compared bit for bit
//! from its renders; here each property is held on the room itself.

use mxm_fx_bucket_verb_dsp::routing::{SOURCES, TARGETS, source, target};
use mxm_fx_bucket_verb_dsp::{
    Activity, Controls, LfoShape, LineReading, Room, Shape, TAP_RAMP_S, TAPS, TapMotion,
};

const FS: f32 = 48_000.0;
/// The room sets its controls every this many samples (`room::CONTROL_EVERY`).
const CONTROL_EVERY: usize = 16;

struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f64 / u32::MAX as f64 * 2.0 - 1.0) as f32
    }
}

fn secs(s: f64) -> usize {
    (s * FS as f64) as usize
}

/// A room with the chips' noise off, so what differs is signal.
fn room(c: &Controls) -> Room {
    let mut room = Room::new(FS, Shape::default(), c);
    for line in room.lines_mut() {
        line.silence_noise();
    }
    for ap in room.diffusers_mut() {
        ap.chip_mut().silence_noise();
    }
    room
}

/// `c` with the route from `source` into `target` present at `amount`.
fn routed(mut c: Controls, target: usize, source: usize, amount: f32) -> Controls {
    c.routing.present[target][source] = true;
    c.routing.amounts[target][source] = amount;
    c
}

/// Both LFOs at their most violent: 20 Hz, a square and a sample and hold.
fn violent(mut c: Controls) -> Controls {
    c.lfo[source::LFO1].rate_hz = 20.0;
    c.lfo[source::LFO1].shape = LfoShape::Square;
    c.lfo[source::LFO2].rate_hz = 20.0;
    c.lfo[source::LFO2].shape = LfoShape::SampleAndHold;
    c
}

/// Half a second of noise, then `tail` seconds of silence, through `room`, stereo: the output and
/// each control period's readings.
fn render(room: &mut Room, tail: f64, seed: u32) -> (Vec<(f32, f32)>, Vec<[LineReading; 2]>) {
    let mut rng = Rng(seed);
    let n = secs(0.5 + tail);
    let mut out = Vec::with_capacity(n);
    let mut readings = Vec::with_capacity(n / CONTROL_EVERY);
    for i in 0..n {
        let x = if i < secs(0.5) { 0.4 * rng.next() } else { 0.0 };
        out.push(room.process(x, -0.5 * x, false));
        if i % CONTROL_EVERY == 0 {
            readings.push(room.readings());
        }
    }
    (out, readings)
}

fn bits(out: &[(f32, f32)]) -> Vec<(u32, u32)> {
    out.iter()
        .map(|(l, r)| (l.to_bits(), r.to_bits()))
        .collect()
}

/// **A route present at amount zero is a room with none, to the bit**, for every target, both
/// sources, at the LFOs' most violent; and the LFOs' own settings, with nothing routed, change
/// nothing at all.
#[test]
fn a_route_at_amount_zero_is_no_route_to_the_bit() {
    // Values off the travels' round numbers, where a trip along a travel and back is not the
    // identity, so only a route that leaves its target alone passes.
    let base = Controls {
        size_s: 0.0371,
        ratio: 1.37,
        couple: 0.83,
        decay_s: 2.7,
        bias: 0.13,
        tone: -0.27,
        drive: 1.3,
        mix: 0.73,
        wobble: 0.37,
        wobble_rate_hz: 0.71,
        ..Controls::default()
    };
    let (still, still_readings) = render(&mut room(&base), 1.0, 11);
    let unrouted_but_moving = violent(base);
    let (moving, _) = render(&mut room(&unrouted_but_moving), 1.0, 11);
    assert_eq!(
        bits(&still),
        bits(&moving),
        "the LFOs' settings moved an unrouted room"
    );
    for t in 0..TARGETS {
        let c = routed(
            routed(violent(base), t, source::LFO1, 0.0),
            t,
            source::LFO2,
            0.0,
        );
        let (out, readings) = render(&mut room(&c), 1.0, 11);
        assert!(
            bits(&out) == bits(&still),
            "target {t}: a route at zero moved the room"
        );
        assert!(readings == still_readings, "target {t}: the readings moved");
    }
}

/// **A removed route leaves its controls where the knob is**: with Size, Ratio, Couple, Decay and
/// Bias moved at full, then every route removed, the clocks, the loop delays and the gains settle
/// where a room never routed has them. What the lines hold is not undone, and need not be.
#[test]
fn a_removed_route_puts_its_controls_back() {
    let base = Controls::default();
    let mut moving = violent(base);
    for t in [
        target::SIZE,
        target::RATIO,
        target::COUPLE,
        target::DECAY,
        target::BIAS,
    ] {
        moving = routed(moving, t, source::LFO1, 1.0);
        moving = routed(moving, t, source::LFO2, -0.6);
    }
    let mut once_routed = room(&moving);
    let mut never = room(&base);
    let mut rng = Rng(3);
    for i in 0..secs(3.0) {
        if i == secs(1.0) {
            once_routed.set_controls(&base);
        }
        let x = 0.3 * rng.next();
        once_routed.process(x, x, true);
        never.process(x, x, true);
        if i == secs(0.5) {
            assert_ne!(
                once_routed.readings()[0].clock_hz,
                never.readings()[0].clock_hz,
                "the routes moved nothing, so this proves nothing"
            );
        }
    }
    for (a, b) in once_routed.readings().iter().zip(never.readings().iter()) {
        let near = |x: f64, y: f64| (x - y).abs() <= 1e-9 * y.abs().max(1.0);
        assert!(near(a.clock_hz, b.clock_hz), "{a:?} against {b:?}");
        assert!(near(a.loop_s, b.loop_s), "{a:?} against {b:?}");
        assert!(
            (a.gain - b.gain).abs() <= 1e-6,
            "the gain did not come back: {a:?} against {b:?}"
        );
    }
}

/// **Every pair is finite and bounded at both ends of its amount**: each target from each LFO at
/// −100 % and +100 %, at the LFOs' most violent, on a room already at its loudest settings.
#[test]
fn every_pair_is_finite_at_both_ends_of_its_amount() {
    let base = violent(Controls {
        decay_s: 20.0,
        drive: 8.0,
        bias: 0.5,
        wobble: 0.5,
        mix: 0.7,
        taps: [[1.0; TAPS]; 2],
        ..Controls::default()
    });
    for t in 0..TARGETS {
        for s in 0..SOURCES {
            for amount in [-1.0, 1.0] {
                let c = routed(base, t, s, amount);
                let (out, _) = render(&mut room(&c), 0.5, 5 + t as u32);
                let peak = out
                    .iter()
                    .fold(0f32, |m, (l, r)| m.max(l.abs()).max(r.abs()));
                assert!(
                    out.iter().all(|(l, r)| l.is_finite() && r.is_finite()) && peak < 50.0,
                    "target {t} from source {s} at {amount}: peak {peak}"
                );
            }
        }
    }
}

/// **An LFO on Size moves the clock after the glide**: a square bends it from one clock to the
/// other within a control period of each edge, where the glide alone takes tens of milliseconds.
#[test]
fn an_lfo_on_size_moves_the_clock_after_the_glide() {
    let mut c = routed(Controls::default(), target::SIZE, source::LFO1, 0.2);
    c.lfo[source::LFO1] = mxm_fx_bucket_verb_dsp::LfoControls {
        rate_hz: 5.0,
        shape: LfoShape::Square,
    };
    let mut room = room(&c);
    room.set_snap(false);
    let mut clocks = Vec::new();
    for i in 0..secs(1.0) {
        room.process(0.0, 0.0, true);
        if i % CONTROL_EVERY == 0 {
            clocks.push(room.readings()[0].clock_hz);
        }
    }
    let (lo, hi) = clocks
        .iter()
        .fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(
        hi / lo > 1.2,
        "the square hardly moved the clock: {lo} to {hi}"
    );
    // Every period is at one end or the other, but for a period at each edge.
    let between = clocks
        .iter()
        .filter(|&&x| (x - lo).abs() > 1e-6 * lo && (x - hi).abs() > 1e-6 * hi)
        .count();
    assert!(
        between <= 12,
        "{between} periods between the two clocks: it glided"
    );
}

/// **The tail waits for the longest Decay the routes can reach**: a Decay route raises the host's
/// tail as the knob raised to its reach would, so a modulated Decay is never cut short.
#[test]
fn the_tail_waits_for_the_longest_decay_the_routes_reach() {
    let tail_of = |c: &Controls| {
        let mut room = room(c);
        for _ in 0..secs(0.1) {
            room.process(0.3, 0.3, true);
        }
        room.tail_samples()
    };
    let knob = Controls::default();
    let reach = Controls {
        decay_s: 20.0,
        ..knob
    };
    let routed = routed(knob, target::DECAY, source::LFO2, 1.0);
    let (at_knob, at_reach, with_route) = (tail_of(&knob), tail_of(&reach), tail_of(&routed));
    assert!(with_route > 4 * at_knob, "{with_route} against {at_knob}");
    assert!(
        with_route.abs_diff(at_reach) <= FS as u32 / 100,
        "{with_route} against the knob at its reach, {at_reach}"
    );
}

/// **Off is the Mix knob at zero, unmodulated**: a Mix route at full with the knob at zero is the
/// dry to the bit and Off; with the knob up, a route that takes Mix to nought never turns the room
/// Off.
#[test]
fn off_is_the_mix_knob_at_zero_whatever_its_routes() {
    let c = routed(
        violent(Controls {
            mix: 0.0,
            ..Controls::default()
        }),
        target::MIX,
        source::LFO1,
        1.0,
    );
    let mut off = room(&c);
    let mut rng = Rng(8);
    for _ in 0..secs(0.5) {
        let x = 0.4 * rng.next();
        let (l, r) = off.process(x, x, true);
        assert_eq!((l.to_bits(), r.to_bits()), (x.to_bits(), x.to_bits()));
    }
    assert_eq!(off.activity(), Activity::Off);

    let c = routed(
        violent(Controls {
            mix: 0.3,
            ..Controls::default()
        }),
        target::MIX,
        source::LFO1,
        -1.0,
    );
    let mut on = room(&c);
    for _ in 0..secs(0.5) {
        let x = 0.4 * rng.next();
        on.process(x, x, true);
        assert_eq!(
            on.activity(),
            Activity::Running,
            "the route turned the room Off"
        );
    }
}

/// A room playing noise for `seconds` at these taps and this motion: each control period's levels
/// in force, A's six then B's.
fn levels(c: &Controls, seconds: f64) -> Vec<[f32; 2 * TAPS]> {
    let mut room = room(c);
    room.set_snap(false);
    let mut rng = Rng(21);
    let mut out = Vec::new();
    for i in 0..secs(seconds) {
        room.process(0.2 * rng.next(), 0.0, true);
        if i % CONTROL_EVERY == CONTROL_EVERY - 1 {
            let [a, b] = room
                .tap_levels()
                .expect("a running room reports its levels");
            let mut both = [0f32; 2 * TAPS];
            both[..TAPS].copy_from_slice(&a);
            both[TAPS..].copy_from_slice(&b);
            out.push(both);
        }
    }
    out
}

/// Every tap's fader at a half, so a motion of a half reaches either end without the clamp.
fn half_open(motion: TapMotion) -> Controls {
    Controls {
        taps: [[0.5; TAPS]; 2],
        motion,
        ..Controls::default()
    }
}

/// **Motion at zero is the still room, to the bit**, whatever its Rate and Smooth; and back at zero
/// after moving, the levels are the faders again.
#[test]
fn motion_at_zero_is_the_still_room_to_the_bit() {
    let still = Controls::default();
    let parked = Controls {
        motion: TapMotion {
            depth: 0.0,
            rate_hz: 17.0,
            smooth: 0.6,
        },
        ..still
    };
    let (a, _) = render(&mut room(&still), 1.0, 13);
    let (b, _) = render(&mut room(&parked), 1.0, 13);
    assert_eq!(bits(&a), bits(&b));

    let mut c = half_open(TapMotion {
        depth: 1.0,
        rate_hz: 9.0,
        smooth: 0.0,
    });
    let mut room = room(&c);
    room.set_snap(false);
    for i in 0..secs(3.0) {
        if i == secs(1.0) {
            c.motion.depth = 0.0;
            room.set_controls(&c);
        }
        room.process(0.1, 0.1, true);
    }
    assert_eq!(
        room.tap_levels(),
        Some([[0.5; TAPS]; 2]),
        "Motion at zero did not land"
    );
}

/// The control periods at which a tap's level changes.
fn changes(series: &[[f32; 2 * TAPS]], tap: usize) -> Vec<usize> {
    series
        .windows(2)
        .enumerate()
        .filter(|(_, w)| w[0][tap] != w[1][tap])
        .map(|(k, _)| k + 1)
        .collect()
}

/// **Smooth at zero reaches each new value within the ramp, and Smooth at full glides the whole
/// step**: at zero a tap moves only in the ramp after each of its steps and holds between them; at
/// full it never holds, each step one glide from the last value to the next.
#[test]
fn smooth_runs_from_a_ramped_step_to_a_glide_across_the_whole_step() {
    let rate = 4.0;
    let period_s = CONTROL_EVERY as f64 / FS as f64;
    let step = (1.0 / rate / period_s).round() as usize;
    let ramp = (TAP_RAMP_S / period_s).ceil() as usize + 1;

    let stepped = levels(
        &half_open(TapMotion {
            depth: 0.5,
            rate_hz: rate as f32,
            smooth: 0.0,
        }),
        3.0,
    );
    for tap in 0..2 * TAPS {
        let moves = changes(&stepped, tap);
        assert!(moves.len() >= 8, "tap {tap} hardly moved: {moves:?}");
        // The moves come in runs no longer than the ramp, one run a step.
        let mut runs = vec![vec![moves[0]]];
        for pair in moves.windows(2) {
            if pair[1] - pair[0] > 1 {
                runs.push(Vec::new());
            }
            runs.last_mut().unwrap().push(pair[1]);
        }
        for run in &runs {
            assert!(
                run.len() <= ramp,
                "tap {tap}: a run of {} periods",
                run.len()
            );
        }
        for pair in runs.windows(2) {
            let gap = pair[1][0] - pair[0][0];
            assert!(
                gap.abs_diff(step) <= 1,
                "tap {tap}: steps {gap} periods apart"
            );
        }
    }

    let glided = levels(
        &half_open(TapMotion {
            depth: 0.5,
            rate_hz: rate as f32,
            smooth: 1.0,
        }),
        3.0,
    );
    for tap in 0..2 * TAPS {
        let held = glided.windows(2).filter(|w| w[0][tap] == w[1][tap]).count();
        // A raised cosine is flat to `f32` only at its two ends.
        assert!(
            held * 50 < glided.len(),
            "tap {tap} held {held} of {} periods: it stepped",
            glided.len()
        );
    }
}

/// **No two taps' sequences are alike, and no two change together**: each tap its own seed, each
/// set off at its own twelfth of a step.
#[test]
fn no_two_taps_move_alike() {
    let series = levels(
        &half_open(TapMotion {
            depth: 0.5,
            rate_hz: 3.0,
            smooth: 0.0,
        }),
        4.0,
    );
    let firsts: Vec<usize> = (0..2 * TAPS).map(|t| changes(&series, t)[0]).collect();
    for a in 0..2 * TAPS {
        for b in a + 1..2 * TAPS {
            let same = series.iter().filter(|l| l[a] == l[b]).count();
            assert!(same * 10 < series.len(), "taps {a} and {b} move alike");
            assert_ne!(firsts[a], firsts[b], "taps {a} and {b} step together");
        }
    }
}

/// **The motion never touches the loop**: the gains, the clocks and the loop delays are the still
/// room's to the bit at any Motion and Smooth, and line B's taps moved or closed never reach line
/// A's sound, whose only way from B is the loop.
#[test]
fn the_motion_never_touches_the_loop() {
    let still = Controls::default();
    let (_, readings) = render(&mut room(&still), 0.5, 17);
    for (depth, smooth) in [(0.4, 0.0), (1.0, 0.5), (1.0, 1.0)] {
        let c = Controls {
            motion: TapMotion {
                depth,
                rate_hz: 13.0,
                smooth,
            },
            ..still
        };
        let (_, moved) = render(&mut room(&c), 0.5, 17);
        assert!(
            moved == readings,
            "Motion {depth}, Smooth {smooth} moved the loop"
        );
    }

    // Line B silent in the output, A hard left: the left is A's wet alone, and B reaches it only
    // through the room's feed.
    let motion = TapMotion {
        depth: 1.0,
        rate_hz: 11.0,
        smooth: 0.0,
    };
    let open = Controls {
        mix: 1.0,
        level: [1.0, 0.0],
        taps: [[0.5; TAPS]; 2],
        motion,
        ..Controls::default()
    };
    let mut closed = open;
    closed.taps[1] = [0.0; TAPS];
    let (a, _) = render(&mut room(&open), 1.0, 19);
    let (b, _) = render(&mut room(&closed), 1.0, 19);
    let worst = a
        .iter()
        .zip(&b)
        .fold(0f32, |m, ((x, _), (y, _))| m.max((x - y).abs()));
    assert!(worst < 1e-6, "B's taps reached A's wet by {worst}");
}
