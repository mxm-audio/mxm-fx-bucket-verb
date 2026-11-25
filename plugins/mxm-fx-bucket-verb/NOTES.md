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
the delay in force is then not the division, and the room display shows the delay in force. A
reachable window like the delay's `time_bounds` needs the DSP to expose its clamp.

## Telemetry

The ring is `out − (1 − Mix)·dry` with Mix the **target**: the room smooths Mix itself and does not
publish its smoothed value, so while Mix moves (about 20 ms) the ring is off by the difference. It
is a display's brightness; at Off and Idle it is exactly zero. The display's geometry is not
telemetry: it is the delays in force after the clamps, from the DSP's pure `delays_in_force` at the
rate activation published (`Telemetry::sample_rate`), because `Room::readings` holds the clocks of
the last sample the room ran and so holds still while it is Idle or Off, which is when somebody is
looking at the panel rather than playing.

## The factory bank

The table is the source, as mxm-bucket-delay's is: a stored value is normalised against log ranges
and enums, so a typed number can look right and be wrong, and the table says what each patch is in
the panel's words instead. The renders run every preset through the plugin as a host loads it, on P1's
four sounds, and share the DSP crate's example support (its stimuli and WAV writer); that support
reaches the delay's noiseless twin, so the plugin takes the delay's `test-hooks` through its
`[dev-dependencies]`, which resolver 3 keeps out of the shipped build.

**Dark repeats carries a faint line near 2.4 kHz** (2026-11-25, its first renders): the 1024 chip at
200 ms is clocked at 2.56 kHz, and the image of the input mirrored about the clock (2.56 kHz less a
snare's 175 Hz) is what the Fixed filter's 2 kHz walls leave at so slow a clock. It decays with the
tail, about 40 dB under it, and is the chip's own sound at that setting, not a fault of the room.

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

## The room display's axis

The axis runs from nought to the longest delay the controls reach (`MAX_SIZE_S / MIN_RATIO`), warped
by `asinh(t / 10 ms)`: linear below the knee, logarithmic above it. A linear axis over a second puts
Init's two lines, 50 and 31 ms, in its first twentieth; a logarithmic one has no nought, so a lane
could not show a line's length. It never rescales, so Size moving both lanes together reads as one
clock, as the brief's §8 asks.

## The interaction tests are the delay's lessons

`tests/dragging_every_control.rs` and `tests/keyboard_stress.rs` are mxm-bucket-delay's, ported: a
host vanished while that editor's faders were dragged (2026-09-06) and while its keyboard cursor was
used (2026-09-23), which is how a panic inside an editor looks from outside. Painting every setting
cannot reach the gesture path; a pointer and every key the cursor answers to can.
