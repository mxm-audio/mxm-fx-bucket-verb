# AGENTS.md — crates/mxm-fx-bucket-verb-dsp

Parent: [`../../AGENTS.md`](../../AGENTS.md)

# Purpose

The room, as plain Rust: two of mxm-bucket-delay's lines, their clocks, their taps, the matrix that
joins them and the gains that decay them. Free of any plugin-framework types, so the whole signal
path is testable with `cargo test` and no host involved. The plan is ops'
`plans/plan-mxm-fx-bucket-verb.md`; P1's measurements and the reasoning behind each contract are in
[NOTES.md](NOTES.md).

# Ownership

Owns `src/` (`lib.rs`, `room.rs`, `matrix.rs`, `tilt.rs`), `examples/` (`bucket_verb_spike.rs`,
`bucket_verb_stability.rs`, `bucket_verb_snap_calibration.rs`, and `support/`) and `Cargo.toml`.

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
- **Not yet here (P3):** the activity contract (Mix at zero is Off), the snap itself, `Tail`, the
  structural fades. Until then a structural change clears the lines at once.

## Realtime and numbers

- No allocation in `process`; `Room::new` allocates (each `Bbd` its longest line).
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
python3 tools/make_page.py                   # the listening page and the sheets of the spike's renders
```

# Child DOX Index

No child AGENTS.md files.
