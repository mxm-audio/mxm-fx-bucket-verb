# AGENTS.md — plugins/mxm-fx-bucket-verb

Parent: [`../AGENTS.md`](../AGENTS.md)

# Purpose

The CLAP and VST3 plugin: the brief's thirty-two parameters, the two layouts, the room's activity
reported to the host, presets, the control map and the telemetry the editor will read. The room and
every measured constant are [`crates/mxm-fx-bucket-verb-dsp`](../../crates/mxm-fx-bucket-verb-dsp/AGENTS.md);
the parameters, Init, presets, display and control map are
[`docs/briefs/mxm-fx-bucket-verb.md`](../../docs/briefs/mxm-fx-bucket-verb.md), the gating document.
P4 of ops' `plans/plan-mxm-fx-bucket-verb.md` built this shell; the editor is P5 and the factory
presets P6. The reasoning behind each contract is in [NOTES.md](NOTES.md).

# Ownership

Owns `src/` (`lib.rs`, `params.rs`, `preset.rs`, `telemetry.rs`), `host-tests/`, `control-map.json`,
`Cargo.toml` and `README.md`. `src/editor/` arrives at P5, `presets/` at P6.

# Local Contracts

## Permanent identifiers

- `CLAP_ID` is `dk.mxm.mxm-fx-bucket-verb` (the owner's R1), assembled from `plugin_name!`,
  **never** from `CARGO_PKG_NAME`. `VST3_CLASS_ID` is its hash written out
  (`identity::the_vst3_class_id_is_the_clap_ids_hash`).
- **Every `#[id]` is the brief's §5, permanent from the first commit.** Chip's positions are
  **stage counts** (1024/3328/4096), never a maker's part number; the 8192 pair is not offered.

## Parameters

- **Thirty-two, exactly the brief's §5** (`there_are_exactly_thirty_two_parameters`), listed once in
  declaration order by `MxmFxBucketVerbParams::all_parameters`, the one list presets walk and the
  editor will bind (`every_parameter_is_listed_once_in_declaration_order`).
- **Init is the brief's Init, Mix 35 %** (`params::DEFAULT_MIX`): `init_is_the_brief`, and
  `init_hands_the_room_the_briefs_room` holds the targets the room is handed to the DSP's own room
  but for Mix.
- **No parameter carries a smoother**: the room smooths, glides and fades its targets itself.
- **The log ranges are a skew with the geometric mean at the middle** (`log_range`): Decay's middle
  is 2 s, Ratio's 1 ([NOTES.md](NOTES.md#log-ranges)).
- **Level is linear gain, Off at the bottom**: the room is handed zero there (`params::level_gain`).
- **Ratio prints `φ` where its three-decimal reading is φ's** and parses `phi`, `φ` and fractions
  (`ratio_reads_and_takes_the_golden_ratio`).
- **Size sync and Rate sync are the collection's one tempo sync**: `params::SIZE_SYNC` (1/64 to 1/8,
  Time direction, clamped to Size's own range) and `params::RATE_SYNC` (the LFO span), resolved
  every block on `MxmFxBucketVerbParams` (`size_s`, `rate_hz`). With no tempo each is its knob.
- **Parameter text is idempotent through the host's normalized conversion**; a formatter that
  changes unit, precision or words chooses the branch from its finer branch's reading, and every
  branch point is probed (`every_parameter_text_survives_the_hosts_round_trip`).

## The room's targets and its activity

- **Each block**: the syncs resolved, `Room::set_shape` (Chip, Filter) and `Room::set_controls`
  with plain targets, then `Room::process` a sample at a time. Allocation is `Room::new`, in
  `activate`; `reset` re-resolves the syncs and empties the room.
- **`Normal` while `Room::is_quiet()`** (Off at Mix zero, or Idle once parked), **`Tail(
  Room::tail_samples())` otherwise**, recomputed every block and counted from now
  (`a_ringing_room_is_tail_and_a_parked_one_is_normal`).
- **Mix at zero is the dry to the bit**, both layouts, from the first block and after a live room
  is turned down (`at_mix_zero_the_output_is_the_dry_to_the_bit_and_normal`).
- **A non-finite input sample is a zero where it enters**, the block bit-identical to one with a
  zero there (`a_non_finite_input_sample_is_a_zero`).
- `Room::lines_mut` and `Room::set_snap` are the DSP's test hooks and never called here.

## Two layouts, and nothing is ever summed

One in → two out and two in → two out; one input feeds both lines, two feed A and B their own
(`both_layouts_and_nothing_is_summed`).

## Telemetry

The meter (`mxm_telemetry::PeakMeter`), the ring (the wet the block added, `out − (1 − Mix)·dry`,
max-combined, reset on read) and the host's tempo, written once a block, for P5's display
([NOTES.md](NOTES.md#telemetry)).

## Presets

- Through `mxm-preset` (`impl mxm_preset::Instrument`), with `CLAP_PRESETS` and `preset_loader`.
- **No factory set until P6, and no `presets/` folder**: the kit's own case for a plugin with none
  ([NOTES.md](NOTES.md#the-empty-factory-bank)); `the_factory_bank_is_init_alone_until_p6` is what
  P6 changes to the brief's twenty-four.

## The control map

`control-map.json` names **only roles the standard already has**: Mix → `fx.reverb`, Size →
`fx.verb_size`, Decay → `fx.verb_decay`. The brief's *Bucket verb* page waits for its roles in
mxm-kit's standard.

# Work Guidance

- The brief is the gating document; implement it, do not re-decide it.
- A law both the plugin and the editor need lives on `MxmFxBucketVerbParams`, never two copies.

# Verification

```bash
export CARGO_TARGET_DIR=$MXM_BUILD_ROOT/effects/mxm-fx-bucket-verb/target   # on Linux
cargo test -p mxm-fx-bucket-verb
cargo clippy -p mxm-fx-bucket-verb --all-targets -- -D warnings
cargo xtask bundle mxm-fx-bucket-verb --release && clap-validator validate "$CARGO_TARGET_DIR/bundled/mxm-fx-bucket-verb.clap"
cargo xtask fetch && cargo test -p mxm-fx-bucket-verb-host-tests
```

The host tests run `mxm-mono-01` into this effect through MXM Player's own worker: the room is
reached and outlives its source, **Mix at zero returns the dry to the bit** (set by loading a state
into the chain's instance, as a host restores a project), the player's bypass does too, the graph
reaches exact silence once the room parks, and the control map loads and names real parameters.

# Child DOX Index

No child AGENTS.md files.
