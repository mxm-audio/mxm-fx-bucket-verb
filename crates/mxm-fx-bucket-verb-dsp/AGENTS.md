# AGENTS.md — crates/mxm-fx-bucket-verb-dsp

Parent: [`../../AGENTS.md`](../../AGENTS.md)

# Purpose

The room, as plain Rust: two of mxm-bucket-delay's lines, their clocks, their taps, the matrix that
joins them and the gains that decay them, their movement: two LFOs on the collection's shared
routing and the tap motion (the brief, §12), and their diffusion: chip allpasses at each line's input
and in its loop (§13). Free of any plugin-framework types, so the whole signal
path is testable with `cargo test` and no host involved. The plan is ops'
`plans/plan-mxm-fx-bucket-verb.md`; the measurements and the reasoning behind each contract are in
[NOTES.md](NOTES.md).

# Ownership

Owns `src/` (`lib.rs`, `room.rs`, `allpass.rs` the chip allpass, `matrix.rs`, `tilt.rs`, `routing.rs` the sources, targets and
graph, `travel.rs` each target's travel, `conformance.rs` the routing as the standard checks it),
`tests/verification.rs` (the plan's Verification), `tests/movement.rs` (P7's), `examples/`
(`bucket_verb_spike.rs`, `bucket_verb_stability.rs`, `bucket_verb_snap_calibration.rs`,
`bucket_verb_cpu_spike.rs`, `bucket_verb_motion_probe.rs`, `bucket_verb_density_sweep.rs`,
`bucket_verb_allpass_gate.rs`, `bucket_verb_diffusion_sweep.rs`, `bucket_verb_density_decay.rs`, and
`support/`) and `Cargo.toml`.

Does **not** own the LFO: both LFOs and the tap motion's twelve are mxm-kit's `mxm_lfo::Lfo`, the
collection's standard one, and the routing's frame, compaction and sum are `mxm-modulation`'s.

Does **not** own the device: the lines and the diffusers are `mxm-bucket-delay-dsp`'s `Bbd`, used as it is (the plan's
R4). A device change belongs there, heard on both products before it lands; if this room ever needs
one the delay does not, it takes a copy, each copied file naming its source commit.

# Local Contracts

## The clocks

- **Size is the clock.** Size sets line A's last tap's delay, and so its clock; there is no delay
  time apart from a clock, so a bigger room is darker, noisier and grainier, as the chips are.
- **One base clock, A's, carries every movement** (Size, its glide, Wobble), and **B's clock is Ratio
  × A's, derived after each**. The clamp to the driver's range is applied to the base clock at
  `[CLOCK_MIN_HZ · max(1, 1/Ratio), CLOCK_MAX_HZ · min(1, 1/Ratio)]`, so B never needs a clamp of its
  own and nothing can break the ratio.
- **`delays_in_force` is the clocks' arithmetic as a pure function**, for the editor's room display:
  it runs `Room::control`'s clamps (`base_clock_range`) and the device's tap rounding, without Wobble
  or the glide, and `the_delays_in_force_are_the_rooms` holds it to a running room.
- **The faster line is held under `HOST_CLOCK_MULTIPLE` × the host's rate**: past it the tracking
  filters sit far above the host's Nyquist and what folds back regenerates. Measured, not derived
  ([NOTES.md](NOTES.md#a-small-room-on-a-long-chip-the-clock-is-held-under-35--the-hosts-rate)).
- **Chip is one of the delay's three single parts** (MN3007, MN3011, MN3005), both lines alike: two
  chips, never the 8192 pair (the owner, 2026-11-25).

## The matrix

- **Couple is a rotation**, `[[c, s], [−s, c]]` with θ = Couple · π/4: orthogonal at every setting,
  so the decay law holds across its travel (`matrix::tests::minus_is_orthogonal_at_every_couple`).
  Never a blend from the identity to a Hadamard: not orthogonal between its ends.
- **Sign Plus** is `[[c, s], [s, c]] / (c + s)`: norm one, not orthogonal, the ring on purpose.
- Takeoff after each line's reconstruction and AC coupling, return at its input ahead of its
  anti-alias filter, as the delay's loop: every lap re-applies the whole chip.

## The decay law

- **The room is fed each line's last tap**, its whole length; the taps reach the output alone
  ([NOTES.md](NOTES.md#the-room-is-fed-the-last-tap)).
- **g_i = 10^(−3·τ_i / T60)** (Jot and Chaigne), τ_i each line's loop delay in force, its last tap's.
  **Re-fit by measurement, never by arithmetic** (the delay's rule).
- **Divided by the chip's slope at rest**, which Bias tips either side of one, and **held under
  `(1 − CEILING_MARGIN)` over its steepest slope** (`room::chip_slopes`), which keeps a loud input
  from leaving a ring ([NOTES.md](NOTES.md#the-ceiling-under-the-curves-steepest-slope)).
  `bucket_verb_stability` is what proves both; rerun it after any change to the loop.

## The taps

- **The bank a line is handed is continuous in its faders and never closes the `Bbd`'s mixer**:
  `b = w·u/|u| + (1 − w)·h`, `w = min(1, |u| / BANK_FLOOR)`, `h` the shape last held. **The faders
  never change who is in the room**; a line's output is scaled by `min(1, |u|)` times its Level
  (`room::tests::the_faders_never_change_the_room`, `reopening_a_different_tap_glides`).

## Tone and Drive

- **Tone is a tilt at the input, once, never inside the loop**: complementary one-poles, the
  high-pass `x − LP(x)`, so the centre is the input (`tilt::tests::the_centre_is_the_input`).
- **Drive scales the input to the chips and the wet back by the same factor**: small-signal gain
  unchanged, the chips' floor and curve traded against the signal.

## The chips' floor, and doing nothing

- **No compander** (the owner, 2026-11-25): the chips' hiss stays put, and P3's snap parks the room
  on a calibrated wait, `K · T_max + lap_max + SNAP_HOLD_S`, K measured by
  `bucket_verb_snap_calibration` ([NOTES.md](NOTES.md#no-compander)).
- **Three activities** (`Activity`): **Running**; **Idle**, nothing in the lines and nothing coming
  in, the core not run and the dry at its share of Mix, woken by any input over `SNAP_LEVEL`;
  **Off**, Mix at zero, the dry to the bit, the lines emptied (`mix_at_zero_is_the_dry_to_the_bit`).
  A room starts Idle, so silence in is exact silence out.
- **The snap**: once the input has stayed under `SNAP_LEVEL` for `SNAP_K · T_max + lap_max +
  SNAP_HOLD_S` (the delay's constants beside `SNAP_K`), the wet fades over `FADE_S`, the lines empty
  and the room is Idle. `T_max` and `lap_max` are judged over the quiet, never at the controls now
  (`a_tail_parks_at_the_wait`, `the_residual_is_under_the_floor_at_the_park`).
- **`Room::tail_samples` is the remaining wait plus `FADE_S`**, counted from now, zero while Idle or
  Off: the plugin's `ProcessStatus::Tail` is this, recomputed every block.
- **A structural change fades**: Chip or Filter set while running fades the wet out, empties the
  lines on the new chip and fades back in; while Idle or Off it applies at once.
- `Room::set_snap(false)` is for measuring harnesses only (P1 measured with the snap disabled).

## Movement (the brief, §12)

- **Two LFOs, the kit's** (`mxm_lfo::Lfo`, each its own seed), free-running at the control rate and
  never restarted by the input: a park, a wake and a structural change leave them where they are;
  while the room is Idle or Off they hold still; only `Room::reset` returns them to their seeds.
- **The routes are the shared routing's**, mxm-mono-01's shape (`routing`): two sources, the ten
  targets off the Lines card in the cards' order, a presence and an amount a pair (`Routing`), summed
  through `mxm_modulation`'s frame and compacted lists (`Graph`). An absent pair contributes nothing
  whatever its amount; a route that becomes present arrives at its depth (`set_controls` arms it).
- **A target's travel is declared once, in `travel`**, its arithmetic nice-plug's `FloatRange`, and
  the plugin builds each target's range from it; an amount is a fraction of the whole travel
  (`FULL_SCALE` one), held to the travel (`Travel::moved`).
- **A route moves its target where the knob moves it**: its offset joins the knob's value before
  the room's smoother where the room smooths that control (Couple, Decay, Tone, Drive, Wobble, Mix)
  and unsmoothed where it does not (Bias, Rate). **Size and Ratio are moved after their glides**, so
  an LFO bends the clock and is not smoothed away. Each live amount is smoothed as a control is
  ([NOTES.md](NOTES.md#where-a-route-enters-the-room)).
- **Exactly the knob's value where the offset is zero** (`room::moved`): with no route present, or a
  route at amount zero, the room runs P6's arithmetic to the bit
  (`a_route_at_amount_zero_is_no_route_to_the_bit`; the plugin's bank renders compared bit for bit).
- **Off is the Mix knob at zero, unmodulated**; a Mix route moves the wet and never turns the room
  Off (`off_is_the_mix_knob_at_zero_whatever_its_routes`).
- **The tail and the snap wait for the longest Decay the routes can reach** (`Room::decay_reach`,
  `Routing::swing`), never less than the Decay in force.
- **The tap motion**: twelve more LFOs, one a tap, each its own seed, sharing a rate, set off at
  phases k/12, read through `random_glide` with the glide `max(Smooth, TAP_RAMP_S × rate)`; added to
  each tap's smoothed fader and held to nought to one, so it moves only what the taps send to the
  output, never the room's feed or the loop's gain (`the_motion_never_touches_the_loop`). Motion's
  smoother lands on zero exactly, so Motion back at zero is the still room again.
- **`Room::tap_levels` is each tap's level in force** while the room runs, and `None` while it is
  Idle or Off, when each tap will start from its fader.

## Diffusion and Density (the brief, §13)

- **A chip allpass is Schroeder's form around one of the delay's chips** (`allpass::ChipAllpass`,
  `DIFFUSER_CHIP`, read at its last tap), so its stability is measured, never assumed: the gains are
  the ones `bucket_verb_allpass_gate` found never to gain ([NOTES.md](NOTES.md#the-chip-allpasses-gains-are-measured)).
- **Diffusion: four in series at each line's input**, after Tone and Drive, at Dattorro's
  `INPUT_DELAYS_S` and `INPUT_GAINS`, each clocked to its delay; **a cascade per input, never a
  summed one**. **Density: one inside each line's loop**, after the matrix, its delay
  `LOOP_FRACTIONS` of its own line's loop and clocked from that line's clock, so Size and Wobble move
  it; held under `LOOP_CLOCK_MULTIPLE` × the host's rate, lower than the lines'; its gain
  `LOOP_GAIN`, the sign turned as Dattorro's tank turns it.
- **Each knob is a share, blended with the direct path**, never the allpass's gain: at zero gain
  an allpass is a plain delay. Density's share is the knob times `DENSITY_TOP`, so a direct path
  always damps what the allpass delays most.
- **At zero neither path is run**: the room without them, to the bit. A share's smoother lands on
  zero (`SHARE_FLOOR`) and its chips empty; raised from zero, a path starts from silence.
- **The decay law with Density is fitted, not derived**: each line's gain is set from its loop delay
  plus `density_delay(d)` times its loop allpass's (`DENSITY_LAW`, from `bucket_verb_density_decay
  fit` and `tools/fit_density_decay.py`), exactly zero at zero
  (`the_density_law_is_its_points_and_nothing_at_zero`, `the_decay_law_holds_per_band` at Density
  50 and 100 %). **Refit after any change to the loop allpass** ([NOTES.md](NOTES.md#the-decay-law-with-density-in-the-loop)).
- They park with the room, and `SNAP_K` is measured with
  them in. Both are LFO targets (`target::DIFFUSION`, `target::DENSITY`).

## Realtime and numbers

- No allocation in `process`, through every activity, a structural change and every route moving
  (`process_allocates_nothing`, a counting allocator); `Room::new` allocates (each `Bbd` its longest
  line).
- **The controls' values are set every `CONTROL_EVERY` samples** (`Room::control`): clocks, gains,
  matrix, banks, pans, the LFOs and the routes, their smoothers stepping at that rate. Mix, the fades
  and the snap stay per sample. The cost is held by `bucket_verb_cpu_spike` against its stated
  budget, still and moving ([NOTES.md](NOTES.md#what-a-block-costs)).
- A non-finite input is a zero where it enters (`mxm_dsp::guard::finite_or`); denormals flushed in
  the DSP; `f64` for the clocks and smoothers.
- `Room::lines_mut` is for tests and examples only (the noiseless twin through the delay's
  `test-hooks`), never for the plugin.

# Work Guidance

- Every constant nobody measured says so beside its definition, with what would replace it.
- Look before reporting: every render set ends with mxm-tools' `sheets/sheets.py`, every sheet read
  before the owner hears anything; listening pages are mxm-twf-synth's `tools/page.py`
  (`../../tools/make_page.py` drives both).

# Verification

```bash
cargo test -p mxm-fx-bucket-verb-dsp
cargo clippy -p mxm-fx-bucket-verb-dsp --all-targets -- -D warnings
cargo +1.87.0 check -p mxm-fx-bucket-verb-dsp --lib   # the MSRV, in a build folder of its own
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_spike -- tools/data/spike
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_stability -- tools/data/stability.tsv
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_snap_calibration -- tools/data/snap-calibration.tsv
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_cpu_spike   # a block's cost against its budget
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_motion_probe -- tools/data/motion-probe   # what the tap motion and the clock routes add
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_allpass_gate -- tools/data/allpass-gate.tsv   # the chip allpasses' stable gains
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_density_decay -- fit > tools/data/density-decay-fit.tsv && python3 tools/fit_density_decay.py tools/data/density-decay-fit.tsv
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_diffusion_sweep -- tools/data/diffusion-sweep && python3 tools/echo_density.py --noiseless tools/data/diffusion-sweep
python3 tools/make_page.py                   # the listening page and the sheets of the spike's renders
python3 tools/test_echo_density.py           # the density tool reads past a quiet gap
```

# Child DOX Index

No child AGENTS.md files.
