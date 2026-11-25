# AGENTS.md — crates/mxm-fx-bucket-verb-dsp

Parent: [`../../AGENTS.md`](../../AGENTS.md)

# Purpose

The room, as plain Rust: two of mxm-bucket-delay's lines, their clocks, their taps, the matrix that
joins them and the gains that decay them. Free of any plugin-framework types, so the whole signal
path is testable with `cargo test` and no host involved. The plan is ops'
`plans/plan-mxm-fx-bucket-verb.md`; P1's measurements and the reasoning behind each contract are in
[NOTES.md](NOTES.md).

# Ownership

Owns `src/` (`lib.rs`, `room.rs`, `matrix.rs`, `tilt.rs`), `tests/verification.rs` (the plan's
Verification), `examples/` (`bucket_verb_spike.rs`, `bucket_verb_stability.rs`,
`bucket_verb_snap_calibration.rs`, `bucket_verb_cpu_spike.rs`, and `support/`) and `Cargo.toml`.

Does **not** own the device: the lines are `mxm-bucket-delay-dsp`'s `Bbd`, used as it is (the plan's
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

## Realtime and numbers

- No allocation in `process`, through every activity and a structural change
  (`process_allocates_nothing`, a counting allocator); `Room::new` allocates (each `Bbd` its longest
  line).
- **The controls' values are set every `CONTROL_EVERY` samples** (`Room::control`): clocks, gains,
  matrix, banks, pans, their smoothers stepping at that rate. Mix, the fades and the snap stay per
  sample. The cost is held by `bucket_verb_cpu_spike` against its stated budget
  ([NOTES.md](NOTES.md#what-a-block-costs)).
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
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_spike -- tools/data/spike
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_stability -- tools/data/stability.tsv
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_snap_calibration -- tools/data/snap-calibration.tsv
cargo run --release -p mxm-fx-bucket-verb-dsp --example bucket_verb_cpu_spike   # a block's cost against its budget
python3 tools/make_page.py                   # the listening page and the sheets of the spike's renders
```

# Child DOX Index

No child AGENTS.md files.
