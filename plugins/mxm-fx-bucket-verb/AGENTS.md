# AGENTS.md — plugins/mxm-fx-bucket-verb

Parent: [`../AGENTS.md`](../AGENTS.md)

# Purpose

The CLAP and VST3 plugin: the brief's thirty-two parameters, §12's fifty for the movement and §13's
ten for Diffusion and Density, the two layouts, the room's activity reported to the host, presets, the control map, the telemetry and
the editor. The room and every measured constant are
[`crates/mxm-fx-bucket-verb-dsp`](../../crates/mxm-fx-bucket-verb-dsp/AGENTS.md); the parameters,
Init, presets, display and control map are
[`docs/briefs/mxm-fx-bucket-verb.md`](../../docs/briefs/mxm-fx-bucket-verb.md), the gating document.
P4 of ops' `plans/plan-mxm-fx-bucket-verb.md` built the shell, P5 the editor, P6 the factory
presets, P7 the movement, P8 the fifty, P9 the diffusion and P10 the fifty again with it. The reasoning behind each contract is in [NOTES.md](NOTES.md).

# Ownership

Owns `src/` (`lib.rs`, `params.rs`, `routes.rs`, `preset.rs`, `telemetry.rs`, `editor.rs` and `editor/`:
`sections.rs` the cards, `display.rs` the room, `binding.rs`), `tests/`
(`dragging_every_control.rs`, `keyboard_stress.rs`, `the_factory_bank.rs`, and `p6-presets/` and
`p8-presets/`: some of P6's and P8's presets as they shipped, for the compatibility test), `host-tests/`, `control-map.json`, `Cargo.toml`
`README.md`, `presets/` (generated) and `examples/` (`build_presets.rs`, the bank's source;
`bucket_verb_preset_renders.rs`).

# Local Contracts

## Permanent identifiers

- `CLAP_ID` is `dk.mxm.mxm-fx-bucket-verb` (the owner's R1), assembled from `plugin_name!`,
  **never** from `CARGO_PKG_NAME`. `VST3_CLASS_ID` is its hash written out
  (`identity::the_vst3_class_id_is_the_clap_ids_hash`).
- **Every `#[id]` is the brief's §5, §12 and §13, permanent** (§5's from the first commit, §12's
  approved by the owner on 2026-11-25, §13's on 2026-11-26). Chip's positions are **stage counts** (1024/3328/4096),
  never a maker's part number; the 8192 pair is not offered.

## Parameters

- **The brief's thirty-two (§5), then the sixty added after them** (§12's fifty, §13's Diffusion,
  Density and their eight route parameters; `there_are_thirty_two_in_the_room_and_sixty_added_after_them`), listed once in declaration order
  by `MxmFxBucketVerbParams::all_parameters`, the one list presets walk: `controls()`, which the
  editor binds, then the routes (`every_parameter_is_listed_once_in_declaration_order`).
- **The twelve targets' ranges are the DSP's travels** (`mxm_fx_bucket_verb_dsp::travel`), built by
  `params::range`: declared once, so a route and the knob it moves cannot disagree
  (`the_travels_are_the_parameters_ranges`, to the bit, against nice-plug's own helpers too).
- **Init is the brief's Init, Mix 35 %** (`params::DEFAULT_MIX`): `init_is_the_brief`, and
  `init_hands_the_room_the_briefs_room` holds the targets the room is handed to the DSP's own room
  but for Mix.
- **No parameter smooths**: the room smooths, glides and fades its targets itself, a route's
  amount too, whose kit-built parameter carries a zero-length smoother.
- **The log ranges are a skew with the geometric mean at the middle** (`Travel::log`): Decay's
  middle is 2 s, Ratio's 1 ([NOTES.md](NOTES.md#log-ranges)).
- **Level is linear gain, Off at the bottom**: the room is handed zero there (`params::level_gain`).
- **Ratio prints `φ` where its three-decimal reading is φ's** and parses `phi`, `φ` and fractions
  (`ratio_reads_and_takes_the_golden_ratio`).
- **Every sync is the collection's one tempo sync**: `params::SIZE_SYNC` (1/64 to 1/8, Time
  direction, clamped to Size's own range) and `params::RATE_SYNC` (the LFO span) for Wobble's Rate,
  both LFOs' and the tap motion's, resolved every block on `MxmFxBucketVerbParams` (`size_s`,
  `rate_hz`, `LfoParams::rate_hz`, `tap_rate_hz`). With no tempo each is its knob.
- **Parameter text is idempotent through the host's normalized conversion**; a formatter that
  changes unit, precision or words chooses the branch from its finer branch's reading, and every
  branch point is probed (`every_parameter_text_survives_the_hosts_round_trip`).

## The movement (the brief, §12)

- **Routes in mxm-mono-01's shape** (`routes`): one `#[nested(id_prefix = "mod_<target>")]` per
  target, a presence `mod_<target>_<source>on` and an amount `mod_<target>_<source>`, the ids written
  out in `ROUTE_IDS` (`the_id_table_is_what_the_derive_produces`), held to the room's declaration by
  `routing_checks::amounts` (`every_route_parameter_says_what_the_room_does`). An amount reads a
  percent of its target's whole travel; Init has no route present.
- **Two LFOs** (`LfoParams`, `lfo1_*` and `lfo2_*`): Rate, sync and Shape, the shape the kit's
  `LfoShapeChoice`. **The tap motion**: `tap_motion`, `tap_rate`, `tap_sync`, `tap_smooth`.
- **Older presets and projects load with what they lack off** (`preset.rs`): every parameter added
  after the room (`MxmFxBucketVerbParams::is_later`: the movement, Diffusion and Density) opts into
  `default_missing_legacy_parameter`; an absent route's dormant amount into
  `omit_captured_parameter`; `Plugin::filter_state` calls `preset::add_later_off`, the switches
  and presences through `mxm_preset::add_switches_off`, the floats and the shapes as their own types
  and their normalised defaults into a loaded preset's baseline
  (`an_older_preset_turns_what_it_lacks_off_and_stays_clean`, on P6's and P8's,
  `an_older_state_restores_the_movement_off_and_stays_clean`; [NOTES.md](NOTES.md#older-presets-and-projects)).

## The room's targets and its activity

- **Each block**: the syncs resolved, `Room::set_shape` (Chip, Filter) and `Room::set_controls`
  with plain targets, the LFOs, the routing and the tap motion among them
  (`the_movement_reaches_the_room`, `diffusion_and_density_reach_the_room`), then `Room::process` a sample at a time. Allocation is `Room::new`, in
  `activate`; `reset` re-resolves the syncs and empties the room.
- **`Normal` while `Room::is_quiet()`** (Off at Mix zero, or Idle once parked), **`Tail(
  Room::tail_samples())` otherwise**, recomputed every block and counted from now
  (`a_ringing_room_is_tail_and_a_parked_one_is_normal`).
- **Mix at zero is the dry to the bit**, both layouts, from the first block and after a live room
  is turned down (`at_mix_zero_the_output_is_the_dry_to_the_bit_and_normal`).
- **A non-finite input sample is a zero where it enters**, the block bit-identical to one with a
  zero there (`a_non_finite_input_sample_is_a_zero`).
- `Room::lines_mut`, `Room::diffusers_mut` and `Room::set_snap` are the DSP's test hooks, never
  called by the plugin; `room_for_test` hands an example the room for them (the bank's noiseless
  impulse responses).

## Two layouts, and nothing is ever summed

One in → two out and two in → two out; one input feeds both lines, two feed A and B their own
(`both_layouts_and_nothing_is_summed`).

## Telemetry

The meter (`mxm_telemetry::PeakMeter`), the ring (the wet the block added, `out − (1 − Mix)·dry`,
max-combined, reset on read), the host's tempo and **the taps' levels in force**
(`Room::tap_levels`, none while the room is quiet), written once a block, and the host's rate,
written at activation (`Telemetry::sample_rate`), for the room display ([NOTES.md](NOTES.md#telemetry)).

## Presets

- Through `mxm-preset` (`impl mxm_preset::Instrument`), with `CLAP_PRESETS` and `preset_loader`.
- **The brief's fifty, diffuse first**, after Init (`the_factory_bank_is_init_and_the_briefs_fifty`):
  rooms, halls, chambers, plates, washes and the chips' own spaces, then six echoes and rings.
- **Diffusion and Density where they fit, and still the chips' sound** (the owner, 2026-11-27: "We
  still want to keep them bbd like"): enough to take the slap off the onset, none on the echoes and
  rings but Echo hall's Density, never Bias, Drive, Tone, Wobble, Chip or Filter changed for it.
  **The rooms and the chips' own spaces take the least Diffusion that brings the onset to 0.7** (the
  owner, 2026-12-01: "raise diffusion"); Bright room, which never reaches it, all of it.
- **Diffuse is measured**: `tools/echo_density.py` on `bucket_verb_preset_renders`' `ir.wav`, the
  first 50 ms and the tail, every reverb preset fused in its tail and none a slap in its onset
  ([NOTES.md](NOTES.md#diffuse-is-a-number-before-it-is-an-ear)).
- **`examples/build_presets.rs` is the bank**: a table in the panel's words, each value through its
  parameter's own parser; `presets/*.json` and `order.txt` are its output, and a hand edit there is
  lost on the next run ([NOTES.md](NOTES.md#the-factory-bank)).
- **No preset clips at −2 dBFS, none is inaudible** (`tests/the_factory_bank.rs`); the bank is
  chosen by ear from `bucket_verb_preset_renders` and `tools/make_page.py`.

## The control map

`control-map.json` names **only roles the standard already has**: Mix → `fx.reverb`, Size →
`fx.verb_size`, Decay → `fx.verb_decay`. **No page of its own, and no new roles in mxm-kit** (the
owner, 2026-11-25; for the beta testers too, 2026-12-01: "keep the standard ones").

## The editor

- **Four Effects cards, Room, Lines, Chip and Movement, in the brief's order** (`sections::TITLES`),
  one bar-less page while they fit, and at the opening size they do
  (`the_opening_size_is_one_page_of_four_cards_in_a_row`). The collection accent, no view bar, no
  developer channel.
- **Diffusion and Density on Room** (§13), a row under Ratio, Couple and Decay, above Sign.
- **The movement on the cards** (§12): LFO 1 and LFO 2 on Movement, each a row (its name, Rate, the
  quarter note, its shapes drawn); the tap motion on Lines after Spread; **each target's routes under
  its card's controls**, the shared `mxm_modulation_params::ui::stack`, in its knobs' order
  (`sections::CARD_TARGETS`, `every_targets_routes_are_on_its_controls_card`), sized by `stack_size`
  with every route revealed.
- **`editor::REFERENCE` is the quarter-4K budget hugged** (`the_opening_size_is_the_budget_hugged`,
  `the_panel_fits_the_editor`); **`editor::MINIMUM` is the widest card**
  (`the_minimum_window_holds_the_widest_card`, the brief's size floor); the pages hold at 1× and 2×
  (`the_pages_hold_at_one_and_two_times`).
- **Room widens only on a split page** (the owner, 2026-12-01: "fix the bucket verb room panel on the
  mac"): its routes are a grid, one stack a line at its floor. Where the window cannot hold the four
  cards side by side (`sections::side_by_side`), Room may take the width its page leaves, up to two
  stacks a line, so a laptop's page holds it without scrolling; elsewhere every card stays as wide as
  its controls, and the opening size is unchanged (`room_widens_only_where_the_cards_are_split`;
  `the_pages_hold_at_one_and_two_times` at a MacBook's 1440 × 780 and three laptop sizes). Only Room
  has the grid ([NOTES.md](NOTES.md#room-on-a-laptops-screen)).
- **The room display's geometry is the DSP's**: `delays_in_force` at `Telemetry::sample_rate`, and
  `matrix`, so display and sound cannot disagree. Its paths' brightness is the ring, on a decibel
  scale, and **each mark's brightness and height its tap's level in force**, the fader while the
  room is quiet; a size never comes from telemetry. Off draws the marks in the rail's colour and an Off badge, and
  moves nothing (`switching_off_does_not_move_anything`, `off_paints_its_badge`).
- **Every parameter is drawn exactly once** (`sections::every_parameter_is_drawn_exactly_once`, a
  route by its stack), and the panel paints every card and control by its label at every setting and
  window size.
- **Every control is dragged and every key pressed through the shipped panel**, both themes, every
  gesture closed, again with every route revealed; the keyboard and tree checks reveal every route
  too (`tests/`; [NOTES.md](NOTES.md#the-interaction-tests-are-the-delays-lessons)).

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
