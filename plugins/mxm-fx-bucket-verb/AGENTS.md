# AGENTS.md — plugins/mxm-fx-bucket-verb

Parent: [`../AGENTS.md`](../AGENTS.md)

# Purpose

The CLAP and VST3 plugin: the brief's thirty-two parameters, the two layouts, the room's activity
reported to the host, presets, the control map, the telemetry and the editor. The room and
every measured constant are [`crates/mxm-fx-bucket-verb-dsp`](../../crates/mxm-fx-bucket-verb-dsp/AGENTS.md);
the parameters, Init, presets, display and control map are
[`docs/briefs/mxm-fx-bucket-verb.md`](../../docs/briefs/mxm-fx-bucket-verb.md), the gating document.
P4 of ops' `plans/plan-mxm-fx-bucket-verb.md` built the shell, P5 the editor and P6 the factory
presets. The reasoning behind each contract is in [NOTES.md](NOTES.md).

# Ownership

Owns `src/` (`lib.rs`, `params.rs`, `preset.rs`, `telemetry.rs`, `editor.rs` and `editor/`:
`sections.rs` the cards, `display.rs` the room, `binding.rs`), `tests/`
(`dragging_every_control.rs`, `keyboard_stress.rs`, `the_factory_bank.rs`), `host-tests/`, `control-map.json`, `Cargo.toml`
`README.md`, `presets/` (generated) and `examples/` (`build_presets.rs`, the bank's source;
`bucket_verb_preset_renders.rs`).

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
max-combined, reset on read), the host's tempo, written once a block, and the host's rate, written at
activation (`Telemetry::sample_rate`), for the room display ([NOTES.md](NOTES.md#telemetry)).

## Presets

- Through `mxm-preset` (`impl mxm_preset::Instrument`), with `CLAP_PRESETS` and `preset_loader`.
- **The brief's twenty-four, Echoes, Corridors, Rooms, Rings and warble, six each**, after Init
  (`the_factory_bank_is_init_and_the_briefs_twenty_four`).
- **`examples/build_presets.rs` is the bank**: a table in the panel's words, each value through its
  parameter's own parser; `presets/*.json` and `order.txt` are its output, and a hand edit there is
  lost on the next run ([NOTES.md](NOTES.md#the-factory-bank)).
- **No preset clips at −2 dBFS, none is inaudible** (`tests/the_factory_bank.rs`); the bank is
  chosen by ear from `bucket_verb_preset_renders` and `tools/make_page.py`.

## The control map

`control-map.json` names **only roles the standard already has**: Mix → `fx.reverb`, Size →
`fx.verb_size`, Decay → `fx.verb_decay`. **No page of its own, and no new roles in mxm-kit** (the
owner, 2026-11-25): the reverb is private and experimental.

## The editor

- **Four Effects cards, Room, Lines, Chip and Movement, in the brief's order** (`sections::TITLES`),
  one bar-less page while they fit, and at the opening size they do
  (`the_opening_size_is_one_page_of_four_cards_in_a_row`). The collection accent, no view bar, no
  developer channel.
- **`editor::REFERENCE` is the quarter-4K budget hugged** (`the_opening_size_is_the_budget_hugged`,
  `the_panel_fits_the_editor`); **`editor::MINIMUM` is the widest card**
  (`the_minimum_window_holds_the_widest_card`, the brief's size floor); the pages hold at 1× and 2×
  (`the_pages_hold_at_one_and_two_times`).
- **The room display's geometry is the DSP's**: `delays_in_force` at `Telemetry::sample_rate`, and
  `matrix`, so display and sound cannot disagree. Its brightness is the ring, on a decibel scale; a
  size never comes from telemetry. Off draws the marks in the rail's colour and an Off badge, and
  moves nothing (`switching_off_does_not_move_anything`, `off_paints_its_badge`).
- **Every parameter is drawn exactly once** (`sections::every_parameter_is_drawn_exactly_once`), and
  the panel paints every card and control by its label at every setting and window size.
- **Every control is dragged and every key pressed through the shipped panel**, both themes, every
  gesture closed (`tests/`; [NOTES.md](NOTES.md#the-interaction-tests-are-the-delays-lessons)).

# Work Guidance

- The brief is the gating document; implement it, do not re-decide it.
- A law both the plugin and the editor need lives on `MxmFxBucketVerbParams`, never two copies.

# Verification

```bash
export CARGO_TARGET_DIR=$MXM_BUILD_ROOT/effects/mxm-fx-bucket-verb/target   # on Linux
cargo test -p mxm-fx-bucket-verb
cargo clippy -p mxm-fx-bucket-verb --all-targets -- -D warnings
# Every page, light and dark, for review -> $CARGO_TARGET_DIR/layout-tree/mxm-fx-bucket-verb/<tag>/
MXM_PICTURES=<tag> cargo test -p mxm-fx-bucket-verb --lib tree_pictures -- --ignored
cargo xtask bundle mxm-fx-bucket-verb && clap-validator validate "$CARGO_TARGET_DIR/bundled/mxm-fx-bucket-verb.clap"
cargo xtask bundle mxm-fx-bucket-verb --release && clap-validator validate "$CARGO_TARGET_DIR/bundled/mxm-fx-bucket-verb.clap"
cargo xtask fetch && cargo test -p mxm-fx-bucket-verb-host-tests
cargo run -p mxm-fx-bucket-verb --release --example build_presets        # the table -> presets/
cargo run -p mxm-fx-bucket-verb --release --example bucket_verb_preset_renders -- tools/data/presets
python3 tools/make_page.py tools/data/presets                            # the listening page and sheets
```

The host tests run `mxm-mono-01` into this effect through MXM Player's own worker: the room is
reached and outlives its source, **Mix at zero returns the dry to the bit** (set by loading a state
into the chain's instance, as a host restores a project), the player's bypass does too, the graph
reaches exact silence once the room parks, and the control map loads and names real parameters.

# Child DOX Index

No child AGENTS.md files.
