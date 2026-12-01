# mxm-fx-bucket-verb — UI design brief

Required by mxm-kit's [`MXM_DESIGN_SYSTEM.md`](https://github.com/mxm-audio/mxm-kit/blob/main/docs/MXM_DESIGN_SYSTEM.md) §14. Answers the ten questions in order, then the parameters, Init, the
presets and the control map, then the deliberate deviations. **P2 of ops' `plans/plan-mxm-fx-bucket-verb.md`,
approved by the owner on 2026-11-25; its ids are permanent from the plugin's first commit.**

**Plugin:** an experimental stereo reverb made of two bucket brigades. Audio in, audio out; no notes.
Product id `dk.mxm.mxm-fx-bucket-verb` (the owner's R1, 2026-11-25).

**An original, not a copy.** The lines are mxm-bucket-delay's model of Panasonic's MN30xx parts
(`research:effects/bucket-brigade-delay.md`); the technique is the feedback delay network
(`research:effects/feedback-delay-network-reverb.md`); the ideas that join them come from Moritz Klein's
video *This analog circuit can sound like any room* (2026), credited in the README. None of the module's
circuit or panel is taken (`research:effects/erica-edu-diy-reverb.md` records what it is). Every number
below attributed to the room was measured at P1 (`crates/mxm-fx-bucket-verb-dsp/NOTES.md`).

---

## 1. Primary sound-design task

**Building a room out of echoes, and hearing how it is built.** One line's repeats; two lines as two
corridors; the corridors joined into a room; and past it, the metallic ring and the warble. Each step is
a control, so the user walks there rather than picking a preset space.

**The device's coupling is kept**, as the delay's brief keeps it: **Size is the clock**, so a bigger room is
a slower sampler, darker, noisier and grainier. There is no room size apart from a clock.

## 2. The parameters users reach for most

Five: **Size**, **Decay**, **Couple**, **Ratio** and **Mix**. Couple and Ratio are what make this reverb
unlike the collection's others: Couple joins or parts the two lines, Ratio decides how often their echoes
meet.

**Thirty-two parameters in the room** (§5), and **fifty more for its movement** (§12): two LFOs and their
routes, and the tap motion. The owner's rule that there is no goal to have few, as long as each does
something (2026-09-05). Twelve of the room's are the two lines' tap faders.

## 3. Signal flow that must be visible

```
  in --+------------------------------- dry x (1-Mix) --------------------------------+--> out
       |                                                                              |
       +->[Tone]->[x Drive]--+--> (+) ->[line A: clock f_A]--taps 1..6->[faders]->[Level, Pan]-+
                             |     ^         |  last tap                                       |
                             |     |         v                                     wet / Drive x Mix
                             |     |   [AC]->[x g_A]--+                                        |
                             |     |                  v                                        |
                             |     +-------------[ M: Couple, Sign ]                           |
                             |     |                  ^                                        |
                             |     |   [AC]->[x g_B]--+                                        |
                             |     v         ^  last tap                                       |
                             +--> (+) ->[line B: clock f_B = Ratio x f_A]--taps->[faders]->[Level, Pan]-+
```

Four facts the panel must carry:

- **One clock drives both lines, at a ratio.** Size moves both, keeping Ratio; the display draws both
  lines' taps at the delays in force.
- **The room is the loop through M**, fed each line's last tap. The taps reach the output alone: they are
  the early reflections, never the loop.
- **Couple and Sign are the matrix.** Couple turns it from two separate loops to one joined room; Sign
  inverts one cross return, or does not.
- **The dry is never processed**, only weighed: `out = (1 − Mix)·dry + Mix·wet`.

## 4. Which controls belong in Play view

**No `Play` view**, and no view bar, as mxm-bucket-delay, mxm-chorus-06 and mxm-folded-spring. Four
cards, following the signal:

| Card | Holds |
|---|---|
| **Room** | Size and Size sync, Ratio, Couple, Sign, Decay, and the room display (§8) |
| **Lines** | line A's six tap faders, Level and Pan; line B's; Spread; the tap motion (§12) |
| **Chip** | Chip, Filter, Bias, Drive, Tone |
| **Movement** | Wobble, Rate and Rate sync; LFO 1 and LFO 2 (§12); Mix |

A route from an LFO sits under the control it moves, on that control's card (§12).

## 5. Advanced controls and their disclosure

**No hidden zone**: every parameter is on the panel, and the cards are the disclosure. Ids are permanent
once written; they are proposed here.

| Parameter (id) | Range, curve, default | What it does that nothing else does |
|---|---|---|
| **Size** (`size`) | 5–250 ms, log; 50 ms | Line A's last tap's delay, and so the base clock. B follows at Ratio. Where the chip cannot reach a value (its clock past 3.5 × the host's rate, or under the driver's floor) the clock stops there and the display shows the delay in force |
| **Size sync** (`size_sync`) | off/on; off | The collection's one tempo sync: Size picks a division from 1/64 to 1/8, A's last tap on it, so Couple at zero is a tempo delay |
| **Ratio** (`ratio`) | 0.25–4, log; φ (1.618) | B's clock over A's. Marks on its scale at 1, 3/2, φ and 2; typed `phi` or `φ` sets the golden ratio. Away from φ the echoes meet, and the room rings at their pattern |
| **Couple** (`couple`) | 0–100 %, linear; 100 % | Turns the matrix from two separate feedback delays (0) to the joined room (100 %). A rotation, so Decay means the same everywhere on it |
| **Sign** (`sign`) | Minus / Plus; Minus | Minus: one cross return inverted, every echo keeps its energy, the tail decays evenly. Plus: the pile-up, the metallic ring, on purpose |
| **Decay** (`decay`) | 0.2–20 s, log; 2 s | T60 at low and mid frequencies, the chips darkening the treble faster lap by lap. At small Sizes with Bias at an end, the ceiling under the chip's steepest slope shortens the longest decay (NOTES) |
| **Chip** (`chip`) | 1024 / 3328 / 4096 stages; 3328 | Both lines' part: the delay's three single chips. Length, noise, bandwidth and distortion together; at one Size a longer chip is a faster, brighter clock. Labelled by stage count, never a maker's part number |
| **Filter** (`filter`) | Tracking / Fixed; Tracking | Tracking: the chips' filters follow their clocks. Fixed: the 2 kHz filters of Panasonic's echo circuits, dark walls whose treble dies within a few laps |
| **Bias** (`bias`) | −1…1, bipolar; 0 | The chips' trimmer: grit either side of the minimum. The loop gain divides out its effect on the slope, so Bias changes the grit, not the length |
| **Spread** (`spread`) | 0–200 %, linear; 100 % | Stretches both lines' tap constellations about their last taps (the delay's Spread) |
| **Tone** (`tone`) | −100…100 %, bipolar; 0 | A tilt at the input, once, never in the loop: the low-pass alone at −100 %, flat at 0, the high-pass alone at +100 %. Pivot 800 Hz, chosen by the owner by ear |
| **Drive** (`drive`) | −12…+18 dB, linear in dB; 0 dB | Level into the chips, the wet scaled back by the same: grit and floor traded, small-signal level unchanged |
| **Wobble** (`wobble`) | 0–100 %, linear; 0 | Moves the base clock, B following: small depths smooth the room, large ones warble, as a bucket brigade does |
| **Rate** (`rate`) | 0.05–8 Hz, log; 0.5 Hz | Wobble's rate |
| **Rate sync** (`rate_sync`) | off/on; off | The collection's tempo sync on Rate, the LFO span |
| **Mix** (`mix`) | 0–100 %, linear; 35 % | The crossfade: the dry alone at 0 (Off), the wet alone at 100 % |
| **Tap 1–6, line A and B** (`a_tap1`…`a_tap6`, `b_tap1`…`b_tap6`) | 0–100 %, linear; tap 6 at 100 %, the rest 0 | The individual delays: each line's six taps at the MN3011's proportions, to the output. Below unity in all they fade the line; above, they are its shape. They never change who is in the room |
| **Level, line A and B** (`a_level`, `b_level`) | −60…+6 dB, off at the bottom; 0 dB | How loud the line is in the wet |
| **Pan, line A and B** (`a_pan`, `b_pan`) | L100…R100; A L100, B R100 | Where the line sits |

**Mix defaults to 35 %**, not the delay's 50 %: a reverb is set under its source more often than an echo is.
The owner's call if not.

## 6. Views

**Space-derived pages** (design system §3.2): Room, Lines, Chip and Movement are four indivisible Effects
cards in that order. They merge to one bar-less page while they fit; narrow or short windows split them
with full-name navigation. No duplicate parameters list, no developer MIDI channel.

## 7. Identity accent

**The collection's, unchanged**, as the delay's and every effect's: §5.3's hues tell instruments apart, and
an effect is told apart by its name in a chain.

## 8. Live visualizations

**One: the room.** Both lines' tap constellations on one time axis that does not rescale itself, at the
delays in force (the clocks after their clamps, from the DSP's own tap table, so display and sound cannot
disagree):

- **Ratio is visible** as the two constellations' lengths, and where their marks line up;
- **Size moves both together**, which teaches that one clock drives them;
- **each mark's brightness is its level in force**, its fader and the tap motion (§12) together, from
  telemetry, so a preset's early reflections read at a glance and the motion is seen moving;
- **the last marks join through the matrix**, drawn as two crossing returns whose weight is Couple, the
  inverted one marked while Sign is Minus.

Brightness of the lines' paths comes from telemetry, **the wet the audio thread added**, so a room that has
parked goes dark. A **level meter** in the app bar, as every editor has.

## 9. What is removed from the source hardware layout, and why

There is no source panel: this is an original. What the module's video showed is kept as ideas and
opened as controls; what its circuit did is not reproduced. **Declared departures from the module**:

- **The delay's chips, not the module's 2048-stage part** (the owner, 2026-11-25), so the room shares the
  delay's measured device.
- **Ratio is exact and a control.** The module's clocks drift from the golden ratio at the top of its range
  (`research:effects/erica-edu-diy-reverb.md`); here B is computed from A, and the metallic end is a choice.
- **Couple and Sign open what the module fixed.** Its lines are always joined, one return inverted.
- **Stereo, and every tap.** The module's wet is line A alone; here A and B have Level and Pan, and twelve
  individual delays reach the output.
- **No compander**, as the module has none: the chips' hiss stays put and the room parks on a calibrated
  timer after silence (P3).

## 10. Minimum size and 200% scale

**Resizable**; the editor's `REFERENCE` and `MINIMUM` and their tests will hold the sizes. Four Effects
cards on the shared paging renderer, each with its floor; the twelve faders stay within the indivisible
Lines card; a fitting multi-card page never scrolls. Zoom 75–200 %; an indivisible overflow scrolls. Keep
the physical window fixed for §15's DPI and zoom gate. The quarter-4K budget, the tested DPI scale and the
painted-label tests are recorded at P5.

## 11. The Off state

Mix at zero is Off, and the editor shows it, as the delay's does: the room display's marks go dark (the
rail's colour, not the accent), and an **Off** badge sits at the display's corner with *Mix is at zero, so
the lines are empty and cost no CPU* on hover. The Mix knob stays as it is: it is the way out. Two
channels, never hue alone.

## 12. Movement: two LFOs and the tap motion (P7)

The owner's trial in newDAWn (2026-11-25): **two LFOs besides Wobble**, assignable to **any parameter
except the Lines card's**; and **a tap motion of its own on the Lines card**, one panel whose settings
the twelve taps share while **each tap gets its own value** ("the actual values should not come from one
LFO, they should be unique for each tab"). **The room's structure does not change.**

### The two LFOs

Free-running, never restarted by the input. **The kit's standard LFO** (the owner, 2026-11-25: "Some of
the LFOs are based on specific machins and so should not be in a library.; but yes make a standard one in
the library"): MXM Modal Synth's general LFO, which copies no machine, lifted into mxm-kit with its shapes,
ids and names; the machines' LFOs stay with their instruments. **No depth control**: each route's amount
is its depth, the collection's shared modulation.

| Parameter (id) | Range, curve, default | What it does |
|---|---|---|
| **LFO 1 Rate** (`lfo1_rate`) | 0.02–20 Hz, log; 0.2 Hz | Its speed |
| **LFO 1 sync** (`lfo1_sync`) | off/on; off | The collection's tempo sync, the LFO span |
| **LFO 1 Shape** (`lfo1_shape`) | Sine / Triangle / Saw up / Saw down / Square / Sample and hold / Smooth random (the kit's, ids `sine` … `smooth_random`); Sine | Sample and hold: a new random value each cycle, held; Smooth random: a raised-cosine glide from one random value to the next |
| **LFO 2** (`lfo2_rate`, `lfo2_sync`, `lfo2_shape`) | as LFO 1; its Rate 0.13 Hz | A second, slower by default so the two do not move in step |

**Targets: the ten continuous controls off the Lines card**: Size, Ratio, Couple and Decay (Room);
Bias, Drive and Tone (Chip); Wobble, Rate and Mix (Movement). **Not the switches** (Sign, Chip, Filter,
the syncs): an LFO flipping one is a structural fade at every edge, a click machine rather than a
movement. Not the LFOs' own controls.

**Routes are the shared modulation's** (`mxm-modulation`, `mxm-modulation-params`): for each target and
LFO an amount `mod_<target>_lfo1` (−100…+100 % of the target's whole travel, in its own curve) and its
presence `mod_<target>_lfo1on`, forty parameters. Each sits under the control it moves, added with
`‹ modulate ›` and removed with its cross.

**Applied in the room at its control rate**, in the target's own travel, then held to it. **After
Size's glide**: an LFO on Size moves the clock as Wobble does, its pitch bend the chips' own, not
smoothed away by the glide. **Off is the Mix knob at zero, unmodulated**: an LFO on Mix moves the wet but
never switches the room Off or parks it. **The tail and the snap use the longest Decay the routes can
reach**, so a modulated Decay is never cut short.

### The tap motion

| Parameter (id) | Range, curve, default | What it does |
|---|---|---|
| **Motion** (`tap_motion`) | 0–100 %, linear; 0 (still) | How far each tap's level moves from its fader, up and down, held to 0–100 % |
| **Rate** (`tap_rate`) | 0.05–20 Hz, log; 1 Hz | How often each tap takes a new value |
| **Rate sync** (`tap_sync`) | off/on; off | The tempo sync, the LFO span |
| **Smooth** (`tap_smooth`) | 0–100 %, linear; 0 | 0: a step to each new value, a sample and hold, with only the faders' 20 ms ramp against clicks (2 ms clicked: the owner, 2026-11-25); 100 %: a smooth glide from one value to the next |

**Each of the twelve taps has its own random sequence**, stepping at the shared Rate but at its own
phase (tap *k* of the twelve at *k*/12 of a step), so they never change together: one panel, twelve
values. A closed tap opens and an open one dips, so Motion alone turns a single echo into a moving
cluster of reflections. **It moves only what the taps send to the output**: the room is fed each line's
last tap at its own level, so the motion never touches the loop and cannot change its stability.

## 13. Diffusion: chip allpasses at the input and in the loop (P9)

The owner's trial of the fifty in newDAWn (2026-11-26): "The are all suffering from the short delauy
slap sound". The two lines make their first echoes as twelve discrete copies, one per tap, inside one
Size, and repeat the cluster every lap: measured, the first 50 ms of the 44 reverb presets has an echo
density of 0.13–0.42, separate echoes. Allpass diffusion is the classic cure (Schroeder, *Natural sounding
artificial reverberation*, JAES 1962; Dattorro, *Effect Design, Part 1: Reverberator and Other
Filters*, JAES 1997): an ideal allpass smears each echo into a burst without changing the level or the
decay, and a chip one nearly does (below). Estimated on the presets' own impulse responses (`tools/diffusion_estimate.py`), Dattorro's four input
allpasses take the first 50 ms to 0.54–0.93 and everything after 50 ms to about 1.0. **The owner chose both kinds, and both made of
bucket-brigade lines** (2026-11-26: "Input and loop diffusion", "Bucket-brigade lines"), so the
diffusion has the chips' grain and noise too. The two lines, Ratio, the matrix and the taps do not
change.

| Parameter (id) | Range, curve, default | What it does that nothing else does |
|---|---|---|
| **Diffusion** (`diffusion`) | 0–100 %, linear; 0 | The share of each line's input that first passes four chip allpasses in series (a cascade per line's input, never a summed one), the rest going in directly: each echo arrives as a burst rather than a click. Their delays Dattorro's input diffusers' (4.8, 3.6, 12.7 and 9.3 ms), each a 1024-stage chip clocked to its delay; their gains his 0.75, 0.75, 0.625 and 0.625 |
| **Density** (`density`) | 0–100 %, linear; 0 | The share of each line's feedback that passes one chip allpass inside the loop, the rest directly: the echoes multiply every lap instead of adding up, so the tail blooms sooner. Its delay a fixed fraction of its own line's loop, clocked from that line's clock, so Size and Wobble move it with the line; its gain Dattorro's decay diffusion, 0.7. **Its top sends 90 % of the feedback through** (the owner, 2026-11-26: "Top at 90 %"): with all of it, one bass octave of a small room rang 1.5 × Decay |

**Why a share and not the allpass's gain**: an allpass at zero gain is not a bypass but a plain delay
(the four in series would add about 30 ms before the room, and one in the loop would lengthen the lap).
So each control blends the direct path with the allpass path. **At 0 the chips are bypassed and not run**:
today's room to the bit, and doing nothing costs nothing. Raised from 0, a path's chips start from
silence, so it fades in with the knob. **Stability and the decay law are measured, not assumed**: a chip
is not an ideal delay, so the allpasses' gains are those the plan's feasibility gate found stable
(Dattorro's own), a loop allpass's clock is held lower than the lines' (faster, it rang inside the
loop), and the loop's decay law is fitted so Decay still means the T60 at every Density. **The cost**:
at 0 nothing; at full, the costliest room is 9.0 % of a core at 96 kHz, on the delay's chips stepped
by recurrence (P9; 23.7 % before), within the plan's 15 %.

**Where they sit**: the input allpasses after Tone and Drive, since they are chips and take the driven
level as the lines do; the loop allpass after the matrix, before the line it feeds. **On the Room card**,
a row of their own under Ratio, Couple and Decay, above Sign. **LFO targets** like every control off the Lines card (the owner's rule for §12):
`mod_diffusion_lfo1`, `mod_density_lfo1` and their LFO 2 twins, each with its presence, eight more route
parameters. **Not on the controller** (no role, as the brief's *Control map* keeps it). Init is 0 and 0:
the room P1 heard.

## Init

The room P1 heard: Chip 3328, Size 50 ms, Ratio φ, Couple 100 %, Sign Minus, Decay 2 s, Tracking, Bias 0,
Spread 100 %, Tone 0, Drive 0 dB, Wobble 0 at 0.5 Hz, each line's tap 6 alone at 100 %, Levels 0 dB, A
left and B right, **Mix 35 %**. **No route present and Motion at zero** (§12): the LFOs run at their
defaults, moving nothing, so Init is still the room P1 heard.

## Factory presets

**Fifty, the collection's number, and diffuse first** (the owner, 2026-11-25: the first draft of
twenty-four was "too delay like", most of it "very short delay feedbacks on the verge of being a comb
filter"; "Just make the sounds more diffuse"). The structure stays; diffusion comes from settings the
owner found by playing: Couple at 100 %, Ratio away from simple ratios, taps open for early reflections,
the tap motion turning them into a moving cluster, Wobble and the LFOs smearing the modes, and Sizes long
enough not to ring as a comb. **Most of the bank is rooms, halls, chambers, plates and washes**; echoes,
corridors and rings stay as a minority that shows what the controls do. Chosen by ear at P8, after the
movement exists; none may clip at −2 dBFS, none inaudible. **Re-tuned at P10 with Diffusion and
Density where they fit, still the chips' sound** (the owner, 2026-11-27: "Update the presets to use it
where it fits. We still want to keep them bbd like"): the halls back on long Sizes, none on the echoes
and rings but Echo hall's Density. **The rooms and the chips' own spaces take the least Diffusion that
brings the onset to 0.7** (the owner, 2026-12-01: "raise diffusion"), Bright room, which never reaches
it, all of it.

## Control map

**Mix fills `fx.reverb`, Size `fx.verb_size` and Decay `fx.verb_decay`**, the roles the spring, the shimmer
and the classic verb already use, where their meaning is the same. **No page of its own** (the owner,
2026-11-25: "i agree"): the reverb is experimental and not out to the beta testers, and the public
standard does not carry roles only it would fill. Every other control stays unmapped, reached through the panel and the host; a
page of its own is a decision of its own if the reverb goes to the beta testers.

## Implementation notes that belong to the brief

- **The device is the delay's crate, as it is**, the lines and the ten diffusers alike. A change there
  changes this room; it is heard on both.
- **The loop's gain law is measured, not reasoned about**: divided by the chip's slope at rest, held under
  its steepest, the faster clock held under 3.5 × the host's rate. `bucket_verb_stability` proves them;
  rerun it after any change to the loop.
- **The snap's K is measured** (`SNAP_K`, `bucket_verb_snap_calibration`), pinned at P3 with its harness
  and raised at P9 with the diffusers in.
- **Ratio's marks** need a value-to-text that prints `φ` at the golden ratio, and a parser that takes it.

## Deliberate deviations from the design system

| § | Rule | Deviation | Why |
|---|---|---|---|
| §14.2 | Three to five parameters users reach for most | Ninety-two parameters (the room's thirty-two, §12's fifty, §13's ten); five named as reached for most | §2, the owner's ruling of 2026-09-05 |
| §5.3 | Each instrument has an identity accent | The collection accent is kept | §7 |
| §14.5 | Advanced controls and disclosure | No advanced zone | §5 |

## Sign-off checklist

- [x] §14's ten questions answered.
- [x] Every parameter has a stated job that no other parameter does (§5).
- [x] Each departure from the module is declared and argued (§9).
- [x] The visualization is fed by the audio thread's own value, its geometry by the DSP's.
- [x] The Off state is carried by two channels, not hue.
- [x] The owner approves this brief (P2's gate), and with it the ids, Mix's default and the control map (2026-11-25: "approved").
- [x] The tilt's pivot settled by ear before P4: 800 Hz (the owner, 2026-11-25).
- [x] The size floor pinned by a test (P5: `the_minimum_window_holds_the_widest_card`; the opening
  size by `the_opening_size_is_the_budget_hugged`, the pages at 1× and 2× by
  `the_pages_hold_at_one_and_two_times`).
- [x] §12's two LFOs, routes and tap motion approved by the owner (2026-11-25: "I approve 1"), and
  with them their ids; built at P7 (P7b and P7c).
- [x] §13's Diffusion and Density approved by the owner (2026-11-26: "yes continue"), and with them
  their ids; built at P9.
