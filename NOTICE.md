# Notice

mxm-fx-bucket-verb — Copyright (C) 2026 mxm. Free software under the GNU General Public License,
version 3 or later: see `LICENSE`. It comes with ABSOLUTELY NO WARRANTY. The MXM name and logo are
not covered by that licence; see `TRADEMARKS.md`.

## Third-party code in its builds

- [mxm-bucket-delay](https://github.com/mxm-audio/mxm-bucket-delay)'s `mxm-bucket-delay-dsp`, the two
  lines — GPL-3.0-or-later, Copyright (C) 2026 mxm.
- [mxm-kit](https://github.com/mxm-audio/mxm-kit) — MIT.

Its tests and examples also use [mxm-classic-verb](https://github.com/mxm-audio/mxm-classic-verb)'s
`mxm-classic-verb-fit` (GPL-3.0-or-later), which no shipped build contains.

Every dependency and its licence is in `Cargo.lock`. The plugin, when it lands, adds nice-plug, egui
and the VST3 bindings, and this notice will list them as mxm-bucket-delay's does.
