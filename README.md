# mxm-fx-bucket-verb

An MXM effect: an experimental stereo reverb made of two bucket brigades. Two of
[mxm-bucket-delay](https://github.com/mxm-audio/mxm-bucket-delay)'s chips are clocked at a locked
ratio, each chip's six taps are individual delays on their own faders, and the two lines are fed
into each other through a matrix that turns from two separate feedback delays into one room. Size is
the clock, so a bigger room is darker, noisier and grainier, as the chips are.

Part of the MXM collection: every instrument, effect and tool lives in its own repository under
[github.com/mxm-audio](https://github.com/mxm-audio), built on
[mxm-kit](https://github.com/mxm-audio/mxm-kit). **In development:** the room's DSP crate and the
CLAP and VST3 plugin around it, [`plugins/mxm-fx-bucket-verb`](plugins/mxm-fx-bucket-verb/README.md),
with its panel, two LFOs that reach the room's controls, a motion that moves each tap on its own, and
fifty factory presets, diffuse first.

## Credit

The ideas come from Moritz Klein's video *This analog circuit can sound like any room* (2026), which
builds a reverb from two bucket brigade chips for Erica Synths' EDU DIY Reverb: two lines at an
irrational ratio of delays, joined with one inverted return, one Decay and one Size for both, and the
tone set outside the loop. This is not that circuit or a copy of the module: the lines are
mxm-bucket-delay's model of Panasonic's MN30xx parts, and every one of those ideas is a control here.

The technique is the feedback delay network: Stautner & Puckette, *Designing Multi-Channel
Reverberators* (Computer Music Journal, 1982), and Jot & Chaigne, *Digital Delay Networks for
Designing Artificial Reverberators* (AES, 1991).

## Building

Rust 1.95 or newer for the plugin, 1.87 for the DSP crate alone.

```bash
cargo test                                        # the fast tier: the DSP crate and the plugin
cargo xtask bundle mxm-fx-bucket-verb --release   # the .clap and .vst3, installed
cargo xtask fetch                                 # the plugin the host tests play into it
cargo test -p mxm-fx-bucket-verb-host-tests       # the slow tier: through MXM Player
cargo run --release --example bucket_verb_spike -- <data dir>   # P1's renders and their analysis
```

## Licence

GPL-3.0-or-later — see [`LICENSE`](LICENSE) and [`NOTICE.md`](NOTICE.md). The MXM name and logo are
trademarks; [`TRADEMARKS.md`](TRADEMARKS.md) says how they may be used.

Contributions are welcome: see [`CONTRIBUTING.md`](CONTRIBUTING.md). How the repository is organised,
and the rules each part keeps, are in [`AGENTS.md`](AGENTS.md).
