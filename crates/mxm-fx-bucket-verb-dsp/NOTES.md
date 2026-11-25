# NOTES — crates/mxm-fx-bucket-verb-dsp

The measurements and reasoning behind [AGENTS.md](AGENTS.md)'s contracts. P1 of ops'
`plans/plan-mxm-fx-bucket-verb.md`, 2026-11-25, at 48 kHz, read from the three examples.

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
largest K was 1.62 (Size 200 ms), so K = 2.025 with the 1.25 headroom; unchanged when the taps' mix
and the compander left. P3 pins it.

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
