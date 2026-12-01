# NOTES.md — plugins/mxm-fx-bucket-verb

The reasoning behind this folder's [AGENTS.md](AGENTS.md). P4 of ops'
`plans/plan-mxm-fx-bucket-verb.md`, 2026-11-25.

## Log ranges

nice-plug's `FloatRange` has no logarithmic variant, only a power skew. The brief's "log" curves
(Size 5–250 ms, Ratio 0.25–4, Decay 0.2–20 s, the rates) are therefore the skew that puts the
range's geometric mean at the middle of the travel, as mxm-classic-verb centres its own: it meets a
log law at both ends and the middle (Decay's 2 s and Ratio's unity are exactly their middles), and
between them differs from one by a few percent of the travel.

**Since P7 the skew is the DSP's** (`Travel::log`, `Travel::gain`): a route moves its target along
the knob's own travel in the room, so the ten targets' ranges are declared there and built here,
and the formulas the plugin's other ranges use are the same functions. They are nice-plug's
arithmetic in `f32`, kept to the bit because a preset stores the normalised position: a range a
rounding away would move every stored value, which the P6 bank's renders, unchanged to the bit,
show it did not.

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

## The taps' levels in force

The display's marks are each tap's level in force, its fader and the tap motion together, which
only the audio thread knows. **While the room is quiet there are none** and a mark is its fader: a
host may stop calling a plugin that reports `Normal` on a quiet input, and the last block it ran
was then a quiet one, so a fader moved afterwards is still drawn where it is. A level from a block
the host has stopped sending is never shown as the fader's.

## Older presets and projects

P6's bank and any project saved before P7 name none of the fifty movement parameters. **A preset**
resolves through `mxm-preset`, which writes the default of a missing parameter that opts into
`default_missing_legacy_parameter` instead of keeping the live value and reporting it, so loading
one over an instance with routes, syncs and Motion on stills it all. **A project** is a state, which
nice-plug restores only as far as it names, so `filter_state` writes the missing ones in: the kit's
`add_switches_off` for the switches and presences, which writes `Bool(false)` and gives a loaded
preset's baseline a zero; the rates, Motion's controls and the amounts as `F32` plain defaults and
the shapes as their ids, because nice-plug reads a value only as its parameter's own type, and their
normalised defaults into the baseline, which that helper does not do. Without the baseline half a
restored project reopens its preset as Modified (the test's falsification).

**P8's bank and any project saved before P9 name none of §13's ten** (Diffusion, Density and their
routes): the same path covers them, every parameter added after the room's thirty-two being one
list (`MxmFxBucketVerbParams::is_later`), so a P8 preset loaded over an instance with both up and
their routes on turns them off and reopens clean (`tests/p8-presets/`: a hall with a Size route, a
pad and Air, as they shipped at `62d26b5`).

**An absent route's dormant amount is not saved** (`omit_captured_parameter`): nothing hears it, and
resolving the omission writes its default, so a saved preset's routes are only the ones it uses.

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

## Diffuse is a number before it is an ear

The owner heard the first draft of the bank as "too delay like" (2026-11-25) and ruled the structure
stays ("Just make the sounds more diffuse"). `tools/echo_density.py` measures each preset's wet
impulse response by Abel & Huang's normalized echo density (AES 2006): near 1 the tail is a diffuse
noise, well under it separate echoes. A two-line room's echoes multiply only as its laps combine, so
its density is set by how many laps fit in the time the ear judges it over. The DSP crate's
`bucket_verb_density_sweep` mapped it (Couple 100 %, Decay 4 s, 2026-11-26), the tail's density at
0.3–1 s with every tap open, Ratio φ and Spread 100 %, without the diffusers:

- Size 10–15 ms 0.98, 20 ms 0.84, 25 ms 0.83, 30 ms 0.74, 40 ms 0.66, 50 ms 0.60, 70 ms 0.52,
  100 ms 0.44;
- the last taps alone at 20 ms 0.52, so opening the taps nearly doubles it;
- Spread 200 % and Ratio 0.78 lower it; φ and 1.27 are the best ratios.

So without them the halls had to stay short, and the owner heard the whole bank slap (2026-11-26:
"The are all suffering from the short delauy slap sound"): the first 50 ms of the 44 reverb presets
read 0.13–0.42, twelve discrete copies a lap. **P10 put Diffusion and Density where they fit**
(the owner, 2026-11-27: "Update the presets to use it where it fits. We still want to keep them bbd
like"): rooms at Diffusion 50–75 % and Density 20–45 %, halls at 75–85 and 50–75 on Sizes of
35–70 ms, plates at 80–95 % Diffusion, washes the most, the chips' own spaces the least (Radio room
35 % and no Density); the echoes and rings none, but Echo hall's Density 60 %, since a loop allpass
smears a synced echo past its division. Nothing that makes the chips' sound was touched. Measured on
each preset's impulse response rendered noiseless, P8's bank and P10's alike (2026-11-27; with the
chips' hiss in, the numbers moved by 0.02 at most, Slap room's tail by 0.08):

- **The onset** (the first 50 ms), 0.13–0.42 at P8: rooms 0.30–0.65, halls 0.48–0.73, the two
  chambers 0.47–0.52, plates 0.65–0.79, Ambience 0.46 and the washes 0.60–0.71, the chips' own
  spaces 0.37–0.73; the echoes and rings 0.04–0.12, Echo hall 0.47. **Seven of the 44 reach the
  plan's onset target of 0.7**; the rest sit where "bbd like" put them, which is the owner's call.
- **The tail**: every reverb preset 0.96–1.05, against P8's 0.72–0.98.
- **Peaks** mostly 0–3 dB lower than P8's, none over −6 dBFS; Endless's lines went to −6 dB, its
  held chord having come out 5 dB louder. None clips at −2 dBFS, none is inaudible
  (`tests/the_factory_bank.rs`).
- **The sheets**: below 45 Hz the held chord gained on Slow bloom (+22 dB) and Dark plate (+12 dB),
  still 47 dB or more under the chord's 100 Hz–8 kHz; the Drive and Bias spaces' sub-bass was P8's.

**Then the rooms and the chips' own spaces were raised to the onset target** (the owner, 2026-12-01:
"raise diffusion", asked whether to keep the bank or raise Diffusion there). Each took the least
Diffusion whose noiseless impulse response reads 0.7 or more in its first 50 ms, swept in 5 % steps
from 35 to 100 % with nothing else moved; the sweep read P10's own numbers at P10's settings.

- **The rooms**: Small and Wood room 85 %, Studio 80, Drum 95, Live and Big 90, Dark 75, Tiled 95,
  Gritty 85, all at 0.70–0.73; **Bright room reads 0.62 at 100 %**, the most it can, its 4096 chip
  at 18 ms. **The chips' own spaces**: Bucket room 95, Lo-fi hall 80, Dusty chamber 100, Wobbly
  room 95, Seasick hall 100, Radio room 65, Warm chamber 90, at 0.70–0.76; Grainy plate already
  read 0.73. **23 of the 44 reach 0.7.** The tails stayed 1.00–1.04; the peaks rose 1.2 dB at most (Seasick hall's held chord), none over −6 dBFS.
- **The halls, chambers, plates and washes were not asked about**: most would need 90–100 %, and
  Hall, Large, Bright, Empty and Small hall, Cloud, Endless, Pad space and Frozen hall read
  0.68–0.70 even at 100 %.
- **Wobbly room's held chord gained 14 dB below 45 Hz**, to 40 dB under its 100 Hz–8 kHz: Wobble
  (50 % at 1.2 Hz) moves the diffusers' clocks with the lines', and at 95 % Diffusion that
  movement reaches the sub-bass. Either alone leaves it at 54–56 dB under (a probe, Wobble off at
  95 % and on at 60 %). The rest moved 0–4 dB there.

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
matching harness both use the build folder. The classic verb's analyser stays at the commit the DSP
crate was measured on; the delay's device moved at P9 to its filters stepped by recurrence
(`fea1886`), and the room was measured again on it; `5012838`, locked since, bounds only the
recurrence's anchor count (no sample changes). P7 moved the kit to `06d90bb`, the first `main` with
`mxm-lfo`, and nothing else: re-resolving would have pointed `dlib` at the other `libloading` the
lock already holds, so that one edge was kept as it was.

## The opening size grew with the routes

P7 put a `‹ modulate ›` line under each of the ten targets and two LFO rows on Movement, so the four
cards are taller and wider: the budget hugged went from 1279 × 451 at P5 to 1471 × 689 (2026-11-25),
still one bar-less page of four cards in a row. With every route revealed the cards outgrow it and
the page scrolls, as an indivisible overflow does; the pictures include a tall window for that state.

## Room on a laptop's screen

The platform check opened the editor on a MacBook at 1440 × 900 points (2026-12-01): the window
1440 × 780 under macOS's menu bar and title bar, against the opening size's 1471 × 813. Four cards
side by side need 1471, so they split onto two pages, Effects and Movement; the page bar took 36
points, and Room, 735 tall at its floor, met a page 668 tall, its last route lines cut.

Making Room shorter everywhere could not fix it: the opening size hugs the tallest card, so a card
in the row is always as tall as the opening row allows, and a split page has that height less its
bar. Only a card shorter on a split page than in the row fits there. Room's six `‹ modulate ›` lines,
one under another, are what make it the tallest (264 of its 735 points; Movement is 610), and a
split page leaves width beside it, 357 points on the MacBook's. So on a split page Room may grow
to two stacks a line, 494 wide and 603 tall; where the cards stand side by side nothing changes, so
neither does the size the editor opens at, nor any picture at it.

Only Room's routes are a grid. A grid's column counts the gap after it, so a grid one column wide is
eight points wider than its stacks: on Chip, whose stacks are its widest row, that widened the card
and split the opening row.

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
