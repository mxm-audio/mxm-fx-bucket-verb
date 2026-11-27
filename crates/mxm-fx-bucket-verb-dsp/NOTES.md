# NOTES — crates/mxm-fx-bucket-verb-dsp

The measurements and reasoning behind [AGENTS.md](AGENTS.md)'s contracts. P1 of ops'
`plans/plan-mxm-fx-bucket-verb.md`, 2026-11-25, at 48 kHz, read from the three examples; P7's
movement and P9's diffusion at the end.

## The decay law holds, and the chips darken each lap

`bucket_verb_spike`'s impulse responses (noise off, wet alone, a −140 dB dither so the analyser has
a floor to read against) through `mxm-classic-verb-fit`'s `analyse_with_method(…, Uncompensated)`:
at Init (Decay 2 s), T30 is 1.99 s from 125 to 500 Hz, 1.97 at 1 kHz, falling to 1.12 at 8 kHz;
Decay 1 s reads 1.00, Decay 6 s 5.86–5.93. The treble's shorter decay is the chips' own filters and
hold, lap after lap: the MN3007 (a slower clock at the same Size) reads 0.45 s at 8 kHz, the MN3005
1.23.

## Bias tips the chip's resting slope, so the gain divides it out

The curve's slope at rest is `f'(offset)`, offset `BIAS_OFFSET · Bias`: 0.979 at Bias +1 (the room
read 1.71 s for Decay 2) and 1.019 at Bias −1, which never decayed at Decay 20 s. Dividing each
line's gain by it (`room::chip_slopes`) put Bias +1 at 1.99 s, Init's reading, and Bias −1 decays.

## The ceiling under the curve's steepest slope

The curve's slope peaks at `1 + a²/(3b) ≈ 1.094` where the input reaches u = −0.75, and at the
smaller `f'(offset − drive)` where it cannot; holding each line's gain under `(1 − CEILING_MARGIN) /
steepest` keeps a loud input from leaving a ring. With Bias at an end it binds: the longest decay at
50 ms is then about 3–4 s (`bucket_verb_stability`, `bias-*`, T60 fit 0.14–0.20 of Decay 20).

## A small room on a long chip: the clock is held under 3.5 × the host's rate

The MN3011 at 8 ms (clocks 208 and 337 kHz, tracking filters at 69 and 112 kHz) never decayed at
Decay 20 s, ceiling or not; at the same Size the Fixed filters and the slower MN3007 decayed, and
at 15 ms (fastest clock 180 kHz, 3.75 × 48 kHz) the MN3011 did too. The line's output is sampled at
the host's rate with energy far above its Nyquist, and what folds back regenerates. So the faster
line's clock is held under `HOST_CLOCK_MULTIPLE` × the host's rate: the smallest room on the MN3011
at Ratio φ and 48 kHz is about 16 ms, the MN3007's about 5 ms. The same filters sit above Nyquist in
mxm-bucket-delay's Tracking mode at its shortest delays; whether it matters there is that product's
question.

## The room is fed the last tap

Each line feeds the room its last tap alone, and its six taps go to the output alone. With the taps'
mix in the loop instead (P1's Return Mix), the `Bbd`'s mixer, which holds uncorrelated taps' level by
√Σb², summed the taps coherently at low frequencies to Σb/√Σb² (√6 with all open) and put the loop
gain over one; scaled back to the weighted average it was stable, but the taps in the loop are a
comb whose gain reaches g only where they line up, so it decayed in 0.2–0.4 s at Decay 2, unrelated
to Decay. The owner dropped it at P1's gate (2026-11-25), so Decay has one meaning everywhere.

## No compander

The chips' floor is handled by P3's timed snap, not a compander (the owner, 2026-11-25). With the
delay's compander on each line, P1 measured an impulse's tail holding at about −65 dBFS rather than
decaying, and no decay at all with the taps' mix in the loop; the compressor lifts a decaying tail on
every lap. The module that prompted this has none either (`research:effects/erica-edu-diy-reverb.md`).

## The snap's K

`bucket_verb_snap_calibration`: 31 settings × burst, ten seconds of noise and ten of a 40 Hz tone at
Drive 8, each residual (noise off) against the floor of an idle render at the same settings and
automation, 50 ms windowed RMS, 10 dB margin, through to the end. Every case reached its floor; the
largest K was 1.62 (Size 200 ms), unchanged when the taps' mix and the compander left, and P7's
movement left it where it was (below). **P9's diffusers raised it**: the largest K is 1.64, Density
100 % at Size 200 ms, so K = 2.05 with the 1.25 headroom (below).

## What the sheets show that P1's numbers do not

- **The chips' second order intermodulates a chord**: every held-chord render gains bands near
  30–55 Hz (the differences between the chord's notes), built up lap after lap. All settings share it.
- **Taps open colour everything at once**: six fixed delays mixed into the output are a comb on the
  dry, the early reflections' own colour.
- **Spectral peakiness** (the analyser's tail texture) reads the ring: Init 6.7, Sign Plus 36.5,
  Size 15 ms 19.1, Wobble 2.9.

## What a block costs

`bucket_verb_cpu_spike`, 96 kHz, both lines at the clock cap (Ratio 1, the smallest Size), every tap
open, Wobble moving the clocks, on the work machine (2026-11-25): with every value computed each
sample, the mean was 9.1 % of a block's time for the 1024 chip and 8.5 % for the 3328 and 4096; with
the clocks held still (`STILL=1`) the 1024 fell to 5.8 %, so the tracking filters' redesign as the
clock moves was about 3 % and the rest the exponentials, powers and sines of the controls. Computing
the controls' values every `CONTROL_EVERY` samples brought the 1024 to 5.4 % and the others to 8.0 %:
at the cap what remains is the bucket brigade itself, three and a half ticks a host sample through
three filters a line. The budget is 15 %, about twice that.

**Moving** (P7, 2026-11-25): the same room with both LFOs at 20 Hz routed to all ten targets (Size's
routes pushing it into its floor, so the clocks stay at the cap) and the tap motion at full and
20 Hz: means of 4.1 % (1024), 6.1 % (3328) and 6.2 % (4096), the worst single block 12.3 %, beside
the still room's 5.3, 7.7 and 7.6 % in the same run. The routes and the twelve tap LFOs cost nothing
the measurement can see at the cap; why the moving room came out below the still one was not chased.

**With the diffusers, on the faster chip** (P9, 2026-11-27, after the delay's filters were stepped by
recurrence, its `NOTES.md`): the costliest room, the smallest Size with Wobble moving and Diffusion
and Density at full, is 9.0 % at 96 kHz and 5.3 % at 48 kHz, where on the exact stepping it was 23.7
and 14.3 %; with both at zero 2.8 % at 96 kHz (7.7 % before). At an ordinary setting (Init's 50 ms,
dense taps, Decay 3 s) the room is 0.75 % of a core at 48 kHz with both off and 4.6 % with both at
full; a 150 ms hall 0.56 and 3.9 %. Nearly all of the diffused cost is the ten chip allpasses, about
0.35 % each at 48 kHz.

## Where a route enters the room

**The knob's own path** (P7b): an LFO is a hand on the knob, so its offset is added to the value the
knob hands the room and goes where the knob goes. Couple, Decay, Tone, Drive, Wobble and Mix
multiply or shape the signal and the room smooths them over 20 ms, so a square or a sample and hold
on one of them is smoothed by that too and never clicks; the cost is depth at the top of the LFOs'
range (a one-pole of 20 ms passes about a third of a 20 Hz swing). Bias and Wobble's Rate the room
takes as they are, so their routes do too.

**The clocks after their glides.** The brief puts Size's route after the glide, so an LFO bends the
clock as Wobble does rather than being smoothed away by an 80 ms glide. **Ratio glides the same way
and is B's clock, so its route goes after its glide too**: P7's call, by the brief's own reason.

**The amounts are smoothed in the room**, at the controls' 20 ms, as every target is, and a route
that becomes present is armed at its depth (mxm-mono-01's rule), so an automated amount does not
zipper and a re-added route does not slide in. The parameters' own smoothers are zero-length.

**Zero is the identity, not a trip along the travel.** Normalising a value and back does not return
it to the bit for most of a travel, so where a target's offset is exactly zero the room takes the
knob's value itself: an unrouted room and a route at amount zero are P6's room. Falsified before
trusted: with every routed target taking the trip, `a_route_at_amount_zero_is_no_route_to_the_bit`
fails at Size.

## The LFOs hold still while the room is quiet

"Free-running, never restarted by the input" (the brief, §12): nothing in the room's activity
restarts them. While it is Idle or Off nothing they move is heard and the core is not run, so they
hold their phase rather than make the quiet room cost anything, and go on from it at the wake. A
host's reset or an activation starts them from their seeds, so a render is repeatable.

## The snap waits for the reach

A modulated Decay's longest is its knob moved by every present amount's magnitude at once, every
LFO at its peak (`Routing::swing`), the larger of the amount set and the amount the room's smoother
holds, so an amount turned down is not trusted before the smoother is. With no route on Decay it
is the Decay in force, P3's.

## P7's measurements (2026-11-25)

- **An unrouted room is P6's to the bit**: P6's twenty-four draft presets rendered through the
  plugin (`bucket_verb_preset_renders`) at `ebc98bc` and after P7, 96 renders and the four dry
  sounds, compared byte for byte: none differs.
- **Stability** (`bucket_verb_stability`, `lfo-*`): both LFOs at ±100 % on Decay, Size and Couple,
  alone and together, at 20 Hz (square, sample and hold) and 0.02 Hz (sine, smooth random), on the
  loudest room (Decay 20 s, Drive +18 dB): all pass with every P1 case, 92 rows; the fitted T60 is
  0.10–0.22 of the longest Decay reached for the fast cases and 0.40–0.44 for the slow, DC under
  4e-4.
- **The snap** (`bucket_verb_snap_calibration`, `lfo-*`): 20 Hz square and sample and hold LFOs on
  Size and Decay at +100 %, each and both, the tap motion at full, at Init's taps and the ladder's:
  every case reached its floor, at K 0.04–0.13 of the 20 s the routes reach, and at most 1.32 of the
  knob's 2 s; the largest K was still Size 200 ms's 1.62, so P7 left `SNAP_K` where it was. Every
  P3 row of the table is unchanged.
- **Falsified before trusted**: the loop test fails with the gain scaled by Motion, the taps test
  with every tap set off at phase nought, the amount-zero test as above.

## The tap motion's step is the faders' 20 ms

At Smooth 0 each tap steps to its new level over `TAP_RAMP_S`, the shortest glide. It was 2 ms, and
it clicked: the owner heard the motion go "into noise and randomness" at Motion 10 %, Rate 1/8 and
Smooth 0 (2026-11-25). A tap's level multiplies the audio, and the collection smooths what does over
5–20 ms; 2 ms was under that. `bucket_verb_motion_probe` measured it on the held chord, wet alone,
the energy below 100 Hz against the still room's (−47 dB of the wet at 10–60 Hz, −49 dB at
60–100 Hz):

- at 2 ms, Motion 100 %, 1 Hz: −40.6 and −36.9 dB; at 8 Hz: −29.1 and −26.4 dB;
- at 20 ms (`SMOOTH_S`): 1 Hz −47.6 and −38.1 dB; 8 Hz −41.0 and −33.1 dB;
- at Smooth 100 %, either: −45.1 and −51.7 dB.

Below 60 Hz the 20 ms step is as clean as the still room at 1 Hz; between 60 and 100 Hz a stepped
level keeps sidebands within its ramp's bandwidth of the chord's lowest partial (165 Hz), the price
of a step that is still a step. The high bands never moved, and the chips' noise is not what the
motion lets through: the probe's noiseless twin measures the same.

## The chip allpasses' gains are measured

A chip is not an ideal delay: its filters roll off above a third of its clock, its curve's slope
passes one, it adds its floor and resamples at its clock. `bucket_verb_allpass_gate` (P9a,
2026-11-26) drove one chip allpass at every gain the room uses and a margin past them, on every
delay it uses (Dattorro's four, the loop's from the shortest the host allows to 75 ms), at Bias's
ends and centre, both Filters, Drive 0 and +18 dB, noiseless and with its noise, by an impulse, a
loud chord and noise, still and with the gain swept, through blends of 25–100 %: Dattorro's input
gains and his decay diffusion, `INPUT_GAINS` and `LOOP_GAIN`, never gained, with a margin to ±0.85. Held at the lines' 3.5 × the host's rate, the
tracking filters passed what folds back at the host's rate, +0.4 dB on a click at 3 ms: harmless at
the input, a ring inside a loop at its ceiling, hence the loop's lower clock below.

**Four input allpasses a cascade, not two**: Dattorro's short pair or his long pair alone
(`bucket_verb_diffusion_sweep cascades`, `CASCADE=` in `bucket_verb_cpu_spike`) dropped the reverb
presets' first 50 ms to 0.40–0.62 in echo density and still cost 16.6–19.5 % at 96 kHz on the exact
stepping, so the four stayed.

## The loop allpass's place, delay and clock

- **After the matrix, before the line it feeds**, so each line's allpass diffuses what both lines
  send it, and **a fixed fraction of its own line's loop**, so Size and Wobble move it with the line.
  `bucket_verb_diffusion_sweep fractions` tried four pairs at Density 100 % across Sizes 50–200 ms and
  the bank's Ratios (φ, 1, 1.27, 1.41, 1.5): none thickened the tail more than 0.01 beyond
  `LOOP_FRACTIONS`, the pair whose delays stand at √2 to each other at φ and never echo together.
- **Its clock is held under `LOOP_CLOCK_MULTIPLE`**: at Density 100 %, Decay 20 s, on every chip at
  Sizes 8–30 ms, Drive 0 and +18 dB, at 44.1 and 48 kHz, held at 3.5 × the host's rate two cases in
  three rang on, at 3.25 none did, and 3.0 keeps a margin. A loop allpass's shortest delay is then
  about 3.6 ms at 48 kHz.

## The decay law with Density in the loop

An allpass delays each frequency by its own amount, and its blend with the direct path loses some of
the loop, so no one delay keeps every mode's T60 (the plan's P9c). `bucket_verb_density_decay fit`
measured the 500 Hz T30 over Size 25–250 ms, Ratio 1, φ and 3, Couple 0, ½ and 1, Decay 2 and 6 s,
each case against its twin at Density 0, and `tools/fit_density_decay.py` took the delay each
Density's gain should be set from, as a multiple `a` of the loop allpass's: `DENSITY_LAW`, the median
per Density (cases the ceiling held left out). Below the top `a` is under zero, the blend's loss
outweighing the allpass's delay; with it, nine cases in ten land within 6 % of their twin.

**Density's top is 90 % of the feedback** (`DENSITY_TOP`; the owner, 2026-11-26: "Top at 90 %").
With all of it through the allpass no direct path is left to damp the frequencies it delays most:
in rooms under about 50 ms one bass octave rang up to 1.5 × Decay. At 0.9 every octave in the line's
band stays within 1.1 × Decay, which `the_decay_law_holds_per_band` holds at Density 50 and 100 %. The
cost is a little density with Diffusion down: the tail's 0.92 instead of 0.98.

## What the diffusers do to the echo density

`bucket_verb_diffusion_sweep` (noiseless, dense taps, Ratio φ, Couple 100 %, Decay 2.5 s) through
`tools/echo_density.py`, the first 50 ms, 50–300 ms and the tail (0.3–1 s):

- at Size 50 ms: none 0.11, 0.30, 0.60; Density 90 % 0.14, 0.66, 0.92; Diffusion 100 % 0.73, 0.99, 0.98;
- at 200 ms: none 0.11, 0.27, 0.30; Density 90 % 0.11, 0.38, 0.68; Diffusion 100 % 0.79, 0.92, 0.96;
  both 0.79, 0.93, 1.01.

So Diffusion takes the slap off the onset and Density fills the tail, and with both a long room is
as diffuse as a short one: the halls went back to long Sizes at P10.

## Stability and the snap with the diffusers in

- **Stability** (`bucket_verb_stability`, `shares-*`, P9): the three chips at Sizes 8, 50 and 200 ms,
  each at Diffusion and Density 100/0, 0/100, 50/50 and 100/100, 25/25 and 75/75 on the 3328 at
  50 ms, both shares automated across their bypass while the room is excited, and both LFO-routed
  (20 Hz square and sample and hold, 0.02 Hz sine), on the loudest room (Decay 20 s): 88 of 88 pass,
  on the exact stepping and again on the delay's recurrence (2026-11-27).
- **The snap** (`bucket_verb_snap_calibration`, `shares-*`): every case reached its floor; the
  largest K, 1.64, is Density 100 % at Size 200 ms, so `SNAP_K` went from P3's 2.025 to 2.05.
  Calibrated on the exact stepping; the recurrence stays within 120 dB of it, and the park tests
  (`the_residual_is_under_the_floor_at_the_park`) pass on it.
- **At zero, the room without them**: `bucket_verb_density_sweep`, `bucket_verb_spike` and
  `bucket_verb_motion_probe` rendered at P8's commit and with P9, 215 files compared byte for byte:
  none differs but the spike's snapped tails, from `SNAP_K`'s change, and with P3's K those are
  identical too (2026-11-26).
