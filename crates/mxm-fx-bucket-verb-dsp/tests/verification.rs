//! P3's verification (ops' `plans/plan-mxm-fx-bucket-verb.md`, *Verification*), the items the unit
//! tests beside the code do not hold: the delay law at every rate, the decay law per band, the
//! coincidences, the ring, the activity contract and the snap, non-finite input, stereo, the pitch
//! bend, the bounds, a loud input's tail, and no allocation in `process`.

use mxm_classic_verb_fit::{Analysis, BandReading, DecayMethod, analyse_with_method};
use mxm_fx_bucket_verb_dsp::{
    Activity, Controls, FilterMode, Line, PHI, Room, SNAP_K, Shape, Sign, TAPS,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

// ---------------------------------------------------------------------------------------------
// Counting allocations on one thread while armed (Verification 18).

struct Counting;
thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<usize> = const { Cell::new(0) };
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if ARMED.with(|a| a.get()) {
            COUNT.with(|c| c.set(c.get() + 1));
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static GLOBAL: Counting = Counting;

// ---------------------------------------------------------------------------------------------

const FS: f32 = 48_000.0;

fn room_at(fs: f32, shape: Shape, c: &Controls, silent: bool) -> Room {
    let mut r = Room::new(fs, shape, c);
    if silent {
        for l in r.lines_mut() {
            l.silence_noise();
        }
        for ap in r.diffusers_mut() {
            ap.chip_mut().silence_noise();
        }
    }
    r
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f64 / u32::MAX as f64 * 2.0 - 1.0) as f32
    }
}

/// Mono layout: `input` then `extra` samples of silence.
fn render(room: &mut Room, input: &[f32], extra: usize) -> (Vec<f32>, Vec<f32>) {
    let n = input.len() + extra;
    let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for i in 0..n {
        let x = input.get(i).copied().unwrap_or(0.0);
        let (a, b) = room.process(x, x, true);
        l.push(a);
        r.push(b);
    }
    (l, r)
}

fn secs(s: f64, fs: f32) -> usize {
    (s * fs as f64) as usize
}

/// 50 ms windowed RMS of both channels, in dB, of the window ending at `end`.
fn window_db(l: &[f32], r: &[f32], end: usize, fs: f32) -> f64 {
    let w = secs(0.05, fs);
    let start = end.saturating_sub(w);
    let p: f64 = (start..end)
        .map(|i| (l[i] as f64).powi(2) + (r[i] as f64).powi(2))
        .sum();
    10.0 * (p / (end - start).max(1) as f64 + 1e-30).log10()
}

/// The wet-only impulse response, noise off, with a seeded floor 140 dB down for the analyser (it
/// reads recordings, whose decays end in one).
fn analysed(shape: Shape, c: &Controls) -> (Analysis, f64) {
    let c = Controls { mix: 1.0, ..*c };
    let mut room = room_at(FS, shape, &c, true);
    let (l, r) = render(&mut room, &[0.5], secs(1.5 * c.decay_s + 1.0, FS));
    let slowest = room
        .readings()
        .iter()
        .map(|x| x.clock_hz)
        .fold(f64::MAX, f64::min);
    let mut d = Rng(0xd17e);
    let l: Vec<f32> = l.iter().map(|v| v + 1e-7 * d.next()).collect();
    let r: Vec<f32> = r.iter().map(|v| v + 1e-7 * d.next()).collect();
    let a = analyse_with_method(&[&l, &r], FS, DecayMethod::Uncompensated)
        .unwrap_or_else(|e| panic!("the analyser refused: {e:?}"));
    (a, slowest)
}

// ---------------------------------------------------------------------------------------------

/// Verification 1: The delay law per line and per tap, through the running line, at every rate.
#[test]
fn the_delay_law_holds_per_tap_at_every_rate() {
    for fs in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let stages = Line::S3328.tap_stages(1.0);
        let clock = 3328.0 / (2.0 * 0.050);
        for k in 0..TAPS {
            let mut taps = [0.0; TAPS];
            taps[k] = 1.0;
            let c = Controls {
                couple: 0.0,
                mix: 1.0,
                decay_s: 0.3,
                taps: [taps, [0.0; TAPS]],
                level: [1.0, 0.0],
                ..Controls::default()
            };
            let mut room = room_at(fs, Shape::default(), &c, true);
            let periods = stages[k].div_ceil(2) as f64;
            let want = periods / clock;
            let (l, _) = render(&mut room, &[0.5], secs(want + 0.006, fs));
            let peak = l
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                .unwrap()
                .0;
            let got = peak as f64 / fs as f64;
            assert!(
                (got - want).abs() < 1e-3,
                "{fs} Hz, tap {}: {got:.4} s against {want:.4}",
                k + 1
            );
            let [a, b] = room.readings();
            assert!((b.clock_hz / a.clock_hz - PHI).abs() < 1e-9);
        }
    }
}

/// Verification 3: The decay law, per octave band, read by the collection's analyser; **and with
/// the loop allpasses in it**, at Density 50 and 100 % (P9c: the law fitted, not derived).
#[test]
fn the_decay_law_holds_per_band() {
    let init = Controls::default();
    let cases = [
        ("init", init),
        (
            "size 25 ms",
            Controls {
                size_s: 0.025,
                ..init
            },
        ),
        (
            "size 150 ms",
            Controls {
                size_s: 0.150,
                ..init
            },
        ),
        ("ratio 1", Controls { ratio: 1.0, ..init }),
        ("ratio 3", Controls { ratio: 3.0, ..init }),
        (
            "couple 0",
            Controls {
                couple: 0.0,
                ..init
            },
        ),
        (
            "couple ½",
            Controls {
                couple: 0.5,
                ..init
            },
        ),
        (
            "decay 0.5",
            Controls {
                decay_s: 0.5,
                ..init
            },
        ),
        (
            "decay 6",
            Controls {
                decay_s: 6.0,
                ..init
            },
        ),
    ];
    let with_density = |density: f32| {
        cases.map(|(id, c)| {
            (
                format!("{id}, density {:.0} %", density * 100.0),
                Controls { density, ..c },
            )
        })
    };
    for (id, c) in cases
        .map(|(id, c)| (id.to_string(), c))
        .into_iter()
        .chain(with_density(0.5))
        .chain(with_density(1.0))
    {
        let (a, slowest) = analysed(Shape::default(), &c);
        let t30 = |b: &mxm_classic_verb_fit::Band| match &b.reading {
            BandReading::Measured(d) => d.t30_s,
            _ => None,
        };
        let band500 = a
            .bands
            .iter()
            .find(|b| (b.centre_hz - 500.0).abs() < 1.0)
            .unwrap();
        let mid = t30(band500).unwrap_or_else(|| panic!("{id}: no 500 Hz reading")) as f64;
        assert!(
            (mid / c.decay_s - 1.0).abs() <= 0.10,
            "{id}: 500 Hz T30 {mid:.2} s for Decay {}",
            c.decay_s
        );
        // No band rings on past Decay, the loop allpasses in it too: Density's top keeps a tenth of
        // the feedback direct, which damps the frequencies an allpass delays most (P9c).
        let ceiling = 1.10;
        for b in &a.bands {
            match t30(b) {
                Some(t) => {
                    let t = t as f64;
                    assert!(
                        t <= ceiling * c.decay_s,
                        "{id}: {} Hz T30 {t:.2} s",
                        b.centre_hz
                    );
                    if b.centre_hz > 2_000.0 {
                        assert!(
                            t <= mid * 1.02,
                            "{id}: {} Hz {t:.2} s outlasts 500 Hz {mid:.2}",
                            b.centre_hz
                        );
                    }
                }
                // Named beforehand: a band above the slower line's bandwidth may hold nothing.
                None => assert!(
                    b.centre_hz as f64 > 0.3 * slowest,
                    "{id}: no reading at {} Hz, inside the line's bandwidth ({:.0} Hz)",
                    b.centre_hz,
                    0.3 * slowest
                ),
            }
        }
    }
}

/// Verification 4: Coincidences: distinct (m, n) paths landing within one host sample of each other.
#[test]
fn the_golden_ratio_meets_least() {
    let count = |ratio: f64| {
        let (ta, tb) = (0.050, 0.050 / ratio);
        let mut t: Vec<f64> = Vec::new();
        for m in 0..60 {
            for n in 0..60 {
                if m + n > 0 {
                    t.push(m as f64 * ta + n as f64 * tb);
                }
            }
        }
        t.sort_by(f64::total_cmp);
        t.truncate(200);
        t.windows(2)
            .filter(|w| w[1] - w[0] < 1.0 / 48_000.0)
            .count()
    };
    let (phi, three_halves, one) = (count(PHI), count(1.5), count(1.0));
    assert!(
        phi < three_halves && phi < one,
        "φ {phi}, 3/2 {three_halves}, 1 {one}"
    );
}

/// Verification 5: Sign does what it says: Plus rings, by the tail's spectral peakiness.
#[test]
fn sign_plus_rings() {
    let peak = |sign| {
        let (a, _) = analysed(
            Shape::default(),
            &Controls {
                sign,
                ..Controls::default()
            },
        );
        let t = a
            .texture_b
            .as_ref()
            .or(a.texture_a.as_ref())
            .expect("a tail texture");
        t.peakiness.expect("a peakiness") as f64
    };
    let (minus, plus) = (peak(Sign::Minus), peak(Sign::Plus));
    assert!(plus > 2.0 * minus, "Minus {minus:.1}, Plus {plus:.1}");
}

/// Verification 10: Mix at zero is the dry to the bit and runs no core, from a fresh room and from a running one.
#[test]
fn mix_at_zero_is_the_dry_to_the_bit() {
    let mut rng = Rng(9);
    let mut fresh = room_at(
        FS,
        Shape::default(),
        &Controls {
            mix: 0.0,
            ..Controls::default()
        },
        false,
    );
    for _ in 0..48_000 {
        let (l, r) = (rng.next() * 0.5, rng.next() * 0.5);
        assert_eq!(fresh.process(l, r, false), (l, r));
    }
    assert_eq!(fresh.activity(), Activity::Off);

    let mut c = Controls {
        decay_s: 4.0,
        ..Controls::default()
    };
    let mut room = room_at(FS, Shape::default(), &c, true);
    let mut exact_from = None;
    for n in 0..96_000 {
        if n == 24_000 {
            c.mix = 0.0;
            room.set_controls(&c);
        }
        let x = rng.next() * 0.5;
        let (l, r) = room.process(x, -x, false);
        if (l, r) == (x, -x) && room.activity() == Activity::Off {
            exact_from.get_or_insert(n);
        } else if exact_from.is_some() {
            panic!("the dry stopped being exact at {n}");
        }
    }
    assert!(
        exact_from.is_some_and(|n| n < 24_000 + 24_000),
        "{exact_from:?}"
    );
    // Woken, the lines hold nothing from before: silence in, exact silence out.
    c.mix = 1.0;
    room.set_controls(&c);
    for _ in 0..4_800 {
        assert_eq!(room.process(0.0, 0.0, false), (0.0, 0.0));
    }
}

/// Verification 11: Silence gives exactly zero; a tail parks at the snap's wait, never sooner, `Tail` counting
/// down to it; turning Decay up in the quiet moves the park later.
#[test]
fn a_tail_parks_at_the_wait() {
    let c = Controls {
        decay_s: 1.0,
        ..Controls::default()
    };
    let mut fresh = room_at(FS, Shape::default(), &c, false);
    for _ in 0..48_000 {
        assert_eq!(fresh.process(0.0, 0.0, true), (0.0, 0.0));
    }
    assert_eq!(fresh.activity(), Activity::Idle);

    let park = |raise_at: Option<usize>| {
        let mut c = c;
        let mut room = room_at(FS, Shape::default(), &c, false);
        let mut rng = Rng(77);
        let burst = secs(0.2, FS);
        let mut parked = None;
        let mut tail_at = None;
        for n in 0..secs(12.0, FS) {
            if Some(n) == raise_at {
                c.decay_s = 2.0;
                room.set_controls(&c);
            }
            let x = if n < burst { rng.next() * 0.3 } else { 0.0 };
            room.process(x, x, true);
            if n == burst + 10_000 {
                tail_at = Some(n + room.tail_samples() as usize);
            }
            if room.activity() == Activity::Idle {
                parked = Some(n);
                break;
            }
        }
        let lap = room.readings()[0].loop_s.max(room.readings()[1].loop_s);
        (burst, parked.expect("parked"), tail_at.unwrap(), lap)
    };
    let (burst, p, tail_at, lap) = park(None);
    let fade = (0.006 * FS as f64).ceil() as usize;
    let want = burst + secs(SNAP_K * 1.0 + 0.0, FS) + secs(lap + 0.05, FS) + fade;
    assert!(p.abs_diff(want) <= 4, "parked at {p}, the wait says {want}");
    assert!(
        tail_at.abs_diff(p) <= 4,
        "Tail said {tail_at}, parked at {p}"
    );
    let (_, later, _, _) = park(Some(burst + secs(0.5, FS)));
    assert!(later > p + secs(1.5, FS), "{later} against {p}");
}

/// Verification 11: The residual is under the chips' floor when the fade starts.
#[test]
fn the_residual_is_under_the_floor_at_the_park() {
    for c in [
        Controls::default(),
        Controls {
            size_s: 0.150,
            decay_s: 6.0,
            ..Controls::default()
        },
    ] {
        let c = Controls {
            mix: 1.0,
            drive: 8.0,
            ..c
        };
        let burst: Vec<f32> = {
            let mut rng = Rng(5);
            (0..secs(0.2, FS)).map(|_| rng.next()).collect()
        };
        let mut noisy = room_at(FS, Shape::default(), &c, false);
        let mut twin = room_at(FS, Shape::default(), &c, true);
        twin.set_snap(false);
        let (nl, nr) = render(&mut noisy, &burst, secs(SNAP_K * c.decay_s + 1.0, FS));
        let (tl, tr) = render(&mut twin, &burst, secs(SNAP_K * c.decay_s + 1.0, FS));
        // The fade starts where the noisy render's wet begins its last 6 ms.
        let lap = noisy.readings()[0].loop_s.max(noisy.readings()[1].loop_s);
        let start = burst.len() + secs(SNAP_K * c.decay_s + lap + 0.05, FS);
        let (floor, residual) = (
            window_db(&nl, &nr, start, FS),
            window_db(&tl, &tr, start, FS),
        );
        assert!(
            residual <= floor - 9.5,
            "Decay {}: residual {residual:.1} dB, floor {floor:.1}",
            c.decay_s
        );
    }
}

/// Verification 15: One non-finite sample followed by audio renders exactly as a zero would.
#[test]
fn a_non_finite_sample_is_a_zero() {
    let c = Controls::default();
    let (mut a, mut b) = (
        room_at(FS, Shape::default(), &c, false),
        room_at(FS, Shape::default(), &c, false),
    );
    let mut rng = Rng(3);
    for n in 0..48_000 {
        let x = rng.next() * 0.4;
        let (bad, good) = if n == 1_000 {
            (f32::NAN, 0.0)
        } else if n == 2_000 {
            (f32::INFINITY, 0.0)
        } else {
            (x, x)
        };
        assert_eq!(
            a.process(bad, bad, true),
            b.process(good, good, true),
            "at {n}"
        );
    }
}

/// Verification 16: Anti-correlated stereo is not silenced.
#[test]
fn anti_correlated_stereo_is_heard() {
    let energy = |sign: f32| {
        let c = Controls {
            mix: 1.0,
            ..Controls::default()
        };
        let mut room = room_at(FS, Shape::default(), &c, true);
        let mut rng = Rng(11);
        let mut e = 0.0f64;
        for n in 0..secs(2.0, FS) {
            let x = if n < secs(0.2, FS) {
                rng.next() * 0.4
            } else {
                0.0
            };
            let (l, r) = room.process(x, sign * x, false);
            e += (l as f64).powi(2) + (r as f64).powi(2);
        }
        e
    };
    let db = 10.0 * (energy(-1.0) / energy(1.0)).log10();
    assert!(db.abs() <= 3.0, "{db:.1} dB");
}

/// Verification 17: Size bends pitch the right way: a tone in the lines falls as Size grows.
#[test]
fn a_growing_size_lowers_what_the_lines_hold() {
    let crossings = |grow: bool| {
        let mut c = Controls {
            couple: 0.0,
            mix: 1.0,
            decay_s: 0.3,
            level: [1.0, 0.0],
            ..Controls::default()
        };
        let mut room = room_at(FS, Shape::default(), &c, true);
        let mut out = Vec::new();
        for n in 0..secs(0.09, FS) {
            if grow && n == secs(0.045, FS) {
                c.size_s = 0.080;
                room.set_controls(&c);
            }
            let x = if n < secs(0.04, FS) {
                (std::f64::consts::TAU * 1000.0 * n as f64 / FS as f64).sin() as f32 * 0.4
            } else {
                0.0
            };
            out.push(room.process(x, x, true).0);
        }
        out[secs(0.055, FS)..secs(0.085, FS)]
            .windows(2)
            .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
            .count()
    };
    let (still, growing) = (crossings(false), crossings(true));
    assert!(
        (growing as f64) < 0.98 * still as f64,
        "{growing} cycles growing, {still} still"
    );
}

/// Verification 14: Bounded and finite at the extremes, at every rate, in both layouts.
#[test]
fn bounded_and_finite_everywhere() {
    for fs in [44_100.0, 96_000.0, 192_000.0] {
        for chip in [Line::S1024, Line::S3328, Line::S4096] {
            for sign in [Sign::Minus, Sign::Plus] {
                for one_input in [true, false] {
                    let c = Controls {
                        size_s: 0.005,
                        ratio: 4.0,
                        decay_s: 20.0,
                        drive: 8.0,
                        bias: -1.0,
                        wobble: 1.0,
                        wobble_rate_hz: 8.0,
                        sign,
                        taps: [[1.0; TAPS]; 2],
                        ..Controls::default()
                    };
                    let mut room = room_at(
                        fs,
                        Shape {
                            chip,
                            filter: FilterMode::Tracking,
                        },
                        &c,
                        false,
                    );
                    let mut rng = Rng(21);
                    for n in 0..secs(0.5, fs) {
                        let x = if n % 4_000 == 7 { f32::NAN } else { rng.next() };
                        let (l, r) = room.process(x, -x, one_input);
                        assert!(
                            l.is_finite() && r.is_finite() && l.abs() < 50.0 && r.abs() < 50.0,
                            "{fs} {chip:?} {sign:?}"
                        );
                    }
                }
            }
        }
    }
}

/// Verification 13: A loud input leaves no ring: the cases that rang at P1, at Decay 20 and Drive 8, decay through
/// 60 dB within the law's time.
#[test]
fn a_loud_input_leaves_no_ring() {
    let base = Controls {
        decay_s: 20.0,
        drive: 8.0,
        mix: 1.0,
        ..Controls::default()
    };
    for (id, shape, c) in [
        (
            "MN3011 at 8 ms",
            Shape::default(),
            Controls {
                size_s: 0.008,
                ..base
            },
        ),
        ("Bias −1", Shape::default(), Controls { bias: -1.0, ..base }),
        (
            "4096, Bias +1, Wobble",
            Shape {
                chip: Line::S4096,
                filter: FilterMode::Tracking,
            },
            Controls {
                bias: 1.0,
                wobble: 1.0,
                wobble_rate_hz: 7.0,
                ..base
            },
        ),
        (
            "Sign Plus",
            Shape::default(),
            Controls {
                sign: Sign::Plus,
                ..base
            },
        ),
    ] {
        let mut room = room_at(FS, shape, &c, true);
        room.set_snap(false);
        let mut rng = Rng(31);
        let input: Vec<f32> = (0..secs(3.0, FS)).map(|_| rng.next()).collect();
        let (l, r) = render(&mut room, &input, secs(1.1 * 20.0 + 1.0, FS));
        let stop = window_db(&l, &r, input.len() + secs(0.06, FS), FS);
        let end = window_db(&l, &r, l.len(), FS);
        assert!(
            end <= stop - 60.0,
            "{id}: {stop:.1} dB at the stop, {end:.1} dB after 23 s"
        );
    }
}

/// Verification 18: No allocation in `process`, through every activity and a structural change.
#[test]
fn process_allocates_nothing() {
    let mut c = Controls::default();
    let mut room = room_at(FS, Shape::default(), &c, false);
    let mut rng = Rng(41);
    ARMED.with(|a| a.set(true));
    for n in 0..secs(7.0, FS) {
        if n == secs(0.5, FS) {
            room.set_shape(Shape {
                chip: Line::S1024,
                filter: FilterMode::Fixed,
            });
        }
        if n == secs(1.0, FS) {
            c.mix = 0.0;
            room.set_controls(&c);
        }
        if n == secs(1.5, FS) {
            c.mix = 0.5;
            room.set_controls(&c);
        }
        let x = if n < secs(2.0, FS) {
            rng.next() * 0.4
        } else {
            0.0
        };
        room.process(x, x, true);
        let _ = room.tail_samples();
    }
    ARMED.with(|a| a.set(false));
    assert_eq!(COUNT.with(|c| c.get()), 0);
    assert_eq!(room.activity(), Activity::Idle);

    // And moving (the brief, §12): both LFOs routed to every target, the tap motion at full, the
    // routes changed and removed while it runs.
    use mxm_fx_bucket_verb_dsp::routing::{SOURCES, TARGETS};
    let mut moving = Controls::default();
    for t in 0..TARGETS {
        for s in 0..SOURCES {
            moving.routing.present[t][s] = true;
            moving.routing.amounts[t][s] = if s == 0 { 0.4 } else { -0.3 };
        }
    }
    moving.lfo[0].shape = mxm_fx_bucket_verb_dsp::LfoShape::SampleAndHold;
    moving.lfo[1].rate_hz = 19.0;
    moving.motion.depth = 1.0;
    moving.motion.rate_hz = 15.0;
    let mut room = room_at(FS, Shape::default(), &moving, false);
    ARMED.with(|a| a.set(true));
    for n in 0..secs(3.0, FS) {
        if n == secs(0.5, FS) {
            moving.routing.present[3] = [false; SOURCES];
            room.set_controls(&moving);
        }
        if n == secs(1.0, FS) {
            room.set_controls(&Controls::default());
        }
        if n == secs(1.5, FS) {
            room.set_controls(&moving);
        }
        let x = if n < secs(2.0, FS) {
            rng.next() * 0.4
        } else {
            0.0
        };
        room.process(x, x, true);
        let _ = room.tail_samples();
        let _ = room.tap_levels();
    }
    ARMED.with(|a| a.set(false));
    assert_eq!(COUNT.with(|c| c.get()), 0, "the moving room allocated");
}
