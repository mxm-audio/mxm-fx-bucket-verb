# Notice

mxm-fx-bucket-verb — Copyright (C) 2026 mxm. Free software under the GNU General Public License,
version 3 or later: see `LICENSE`. It comes with ABSOLUTELY NO WARRANTY. The MXM name and logo are
not covered by that licence; see `TRADEMARKS.md`.

## Third-party code in its builds

- [mxm-bucket-delay](https://github.com/mxm-audio/mxm-bucket-delay)'s `mxm-bucket-delay-dsp`, the two
  lines — GPL-3.0-or-later, Copyright (C) 2026 mxm.
- [mxm-kit](https://github.com/mxm-audio/mxm-kit) — MIT.
- nice-plug ([mxm-audio/nice-plug](https://github.com/mxm-audio/nice-plug)) — ISC, Copyright (c)
  2022-2024 Robbert van der Helm.
- The VST3 bindings, the `vst3` crate — MIT or Apache-2.0, generated from Steinberg's VST 3 SDK
  3.8.0, which is MIT: Copyright (c) 2025, Steinberg Media Technologies GmbH, its notice below.

The plugin has no editor yet: egui, egui-baseview and the Inter typeface `mxm-ui` embeds join its
builds with the editor, and this notice with them, as mxm-bucket-delay's lists them.

Its tests and examples also use [mxm-classic-verb](https://github.com/mxm-audio/mxm-classic-verb)'s
`mxm-classic-verb-fit` (GPL-3.0-or-later), and its host tests
[MXM Player](https://github.com/mxm-audio/mxm-player) (GPL-3.0-or-later); no shipped build contains
either.

Every dependency and its licence is in `Cargo.lock`; a release lists them in full.

VST is a registered trademark of Steinberg Media Technologies GmbH.

## Steinberg's VST 3 SDK licence

```text
MIT License

Copyright (c) 2025, Steinberg Media Technologies GmbH

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
