# mxm-fx-bucket-verb

An experimental stereo reverb made of two bucket brigades, a CLAP and a VST3.

Not affiliated with, endorsed by, or associated with Panasonic, Matsushita or Erica Synths. No
third-party trademark is used to name this product or any of its controls.

## What it is

Two of [mxm-bucket-delay](https://github.com/mxm-audio/mxm-bucket-delay)'s chips, one a line. One
clock drives both, the second at a ratio of the first, so their echoes meet as rarely or as often as
that ratio says. Each line's last tap feeds a matrix that turns from two separate feedback delays
into one joined room, and each chip's six taps reach the output on their own faders: twelve
individual delays, the room's early reflections.

**Size is the clock**, as it is in the delay: a bigger room is a slower sampler, so it is darker,
noisier and grainier. There is no room size apart from a clock.

**Today it is the plugin and its panel**: four cards, Room, Lines, Chip and Movement, and the room
drawn above them, both lines' echoes on one time scale at the delays in force, each as bright as it
is loud. Two LFOs reach the room's controls, and a motion moves each echo on its own. Fifty
factory presets, diffuse first: rooms, halls, chambers and plates, ambiences and washes, the chips' own
lo-fi spaces, and a few echoes and rings.

## The controls

**Size** — line A's last echo, 5 to 250 ms, and so the clock both lines run from. **Size sync**
puts it on a note value from 1/64 to 1/8 of the host's tempo.

**Ratio** — line B's clock over A's, 0.25 to 4. At φ, the golden ratio, the two lines' echoes
coincide least; type `phi` to set it. At 3/2, 2 or 1 they meet in a pattern, and the room rings at
it.

**Couple** — from two separate feedback delays (0) to one joined room (100 %). **Sign** — *Minus*
inverts one return, so the tail decays evenly; *Plus* lets coinciding echoes pile up into a metallic
ring.

**Decay** — the time the room takes to fall by 60 dB at low and middle frequencies, 0.2 to 20 s; the
chips darken the treble faster on every pass.

**Chip** — 1024, 3328 or 4096 stages, both lines alike. **Filter** — *Tracking* follows the clock,
*Fixed* is a dark 2 kHz. **Bias** — grit either side of the cleanest setting. **Spread** — stretches
each line's taps about its last.

**Tone** — a tilt before the lines, dark to bright. **Drive** — level into the chips, the room's
level kept: grit and hiss traded.

**Wobble** and **Rate** — the clock moved slowly: a smoother room at small depths, a warble at large
ones. **Rate sync** follows the host's tempo.

**Tap 1–6, Level and Pan, line A and B** — each line's echoes, its loudness in the room, and its
place. By default each line's last echo alone, A left and B right.

**Mix** — the dry alone at 0, the room alone at 100 %; 35 % to start. At 0 the effect is off and
costs nothing.

## Movement

**LFO 1 and LFO 2** — two slow movers on the Movement card, each a **Rate** (0.02 to 20 Hz, or a
note value with its **sync**) and a **Shape**: sine, triangle, saw up, saw down, square, sample and
hold, smooth random. Neither moves anything until you route it: under each of the ten controls off
the Lines card (Size, Ratio, Couple, Decay, Bias, Drive, Tone, Wobble, Rate and Mix), **‹ modulate ›**
adds a row for an LFO, whose depth is a percent of that control's whole travel either way, and its
cross takes it away again. An LFO on Size bends the room's pitch as Wobble does; one on Mix never
turns the effect off.

**Motion, Rate, Rate sync and Smooth** — on the Lines card, the tap motion: each of the twelve echoes'
levels wanders from its fader by up to **Motion**, every echo on a random path of its own, taking a
new value at **Rate**; **Smooth** turns each jump into a glide. A closed echo opens and an open one
dips, so one echo becomes a moving cluster of reflections, and the room itself is never touched.

## Credit

The ideas come from Moritz Klein's video *This analog circuit can sound like any room* (2026); see
the repository's [README](../../README.md).

## Building

Rust 1.95 or newer.

```bash
cargo test -p mxm-fx-bucket-verb
cargo xtask bundle mxm-fx-bucket-verb --release   # the .clap and .vst3, installed
```
