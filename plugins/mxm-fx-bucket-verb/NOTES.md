# NOTES.md — plugins/mxm-fx-bucket-verb

The reasoning behind this folder's [AGENTS.md](AGENTS.md). P4 of ops'
`plans/plan-mxm-fx-bucket-verb.md`, 2026-11-25.

## Log ranges

nice-plug's `FloatRange` has no logarithmic variant, only a power skew. The brief's "log" curves
(Size 5–250 ms, Ratio 0.25–4, Decay 0.2–20 s, Rate 0.05–8 Hz) are therefore the skew that puts the
range's geometric mean at the middle of the travel, as mxm-classic-verb centres its own: it meets a
log law at both ends and the middle (Decay's 2 s and Ratio's unity are exactly their middles), and
between them differs from one by a few percent of the travel.

## Size sync's window is Size's range

`SIZE_SYNC` clamps a division to Size's own 5–250 ms, not to what the chip can reach: the room's
clamp to the driver's range and to `HOST_CLOCK_MULTIPLE` × the host's rate depends on Ratio and the
host's rate, and is the DSP's (`Room::control`), not public as a window. A division the chip cannot
reach is clamped by the room, which stops the clock there, as Size free does (the brief, §5, Size):
the delay in force is then not the division, and the display (P5) shows the delay in force. A
reachable window like the delay's `time_bounds` needs the DSP to expose its clamp.

## Telemetry

The ring is `out − (1 − Mix)·dry` with Mix the **target**: the room smooths Mix itself and does not
publish its smoothed value, so while Mix moves (about 20 ms) the ring is off by the difference. It
is a display's brightness; at Off and Idle it is exactly zero. The display's geometry, the delays in
force after the clamps, is the editor's to read from the DSP (P5); `Room::readings` holds the clocks
of the last sample the room ran.

## The empty factory bank

The brief's twenty-four presets are P6's, chosen by ear. The kit already handles a plugin with no
factory set, so nothing is stubbed: with no `presets/` folder, `cargo xtask bundle` checks, stages and
installs none (mxm-xtask's `presets`), `mxm_preset::read_factory_dir` reads a missing folder as
empty, and nice-plug's preset provider declares no factory location for a folder that is not there.
`CLAP_PRESETS` and `preset_loader` are in place, so a user's own presets load through a host and
P6 only adds the folder and its `order.txt`. clap-validator's three preset-discovery tests pass with
it so.

## The host tests set Mix through a state

MXM Player sends an effect no parameter events of its own (its sequencer's locks reach one only as
modulation), so the host test sets Mix to zero the way a host restores a project: it saves the
chain instance's state, changes `mix` in its JSON and loads it back, through `clack-extensions`'
state extension at the player's own version. nice-plug reactivates the plugin under its lock, so
the room is rebuilt at Mix zero and is Off from the first block.

## The lock

The kit, the nice-plug fork and MXM Player are locked on their mains of 2026-11-25, newer than the
siblings' (mxm-kit `7b9130b`, MXM Player `ba78bb5`): the harness and `xtask fetch` at those
revisions look for bundles in the checkout's `target/` rather than the build folder under
`MXM_BUILD_ROOT`, so on Linux the host tests would skip; from the kit's `348416f` and the player's
matching harness both use the build folder. The delay's device and the classic verb's analyser stay
at the commits the DSP crate was measured on.

## The editor's forks

egui-baseview and nice-plug-egui are not patched until the editor uses them: an unused patch is
listed under `[[patch.unused]]` in `Cargo.lock`, which is also how a fork silently dropped by a newer
upstream looks, and `ws status` warns on it.
