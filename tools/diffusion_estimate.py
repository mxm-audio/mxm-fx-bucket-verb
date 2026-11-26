"""What input diffusion would do to the presets, estimated before it is built (P9 of ops'
`plans/plan-mxm-fx-bucket-verb.md`, Revision 22): each preset's wet impulse response
(`bucket_verb_preset_renders`' `ir.wav`) convolved with Dattorro's four input allpasses, and the echo
density of both, in the first 50 ms from the first arrival, at 50-300 ms and at 0.3-1 s.

An estimate: it treats the room as linear, which its chips nearly are at these levels, and the
allpasses as ideal, which chip allpasses are not. P9 measures the real thing.

Dattorro, *Effect Design, Part 1: Reverberator and Other Filters* (JAES 45(9), 1997): input diffusers of
142, 107, 379 and 277 samples at 29.761 kHz, gains 0.75, 0.75, 0.625 and 0.625.

    python3 tools/diffusion_estimate.py tools/data/presets
"""

import sys
from pathlib import Path

import numpy as np

from echo_density import read_wav, profile

DELAYS_MS = [142 / 29.761, 107 / 29.761, 379 / 29.761, 277 / 29.761]
GAINS = [0.75, 0.75, 0.625, 0.625]
WINDOWS = [(0.0, 0.05), (0.05, 0.30), (0.30, 1.0)]


def allpass_cascade(n, rate):
    """The cascade's impulse response, n samples: Schroeder's allpass, y = -g x + x[n-d] + g y[n-d]."""
    x = np.zeros(n)
    x[0] = 1.0
    for d_ms, g in zip(DELAYS_MS, GAINS):
        d = int(round(d_ms * rate / 1000))
        y = np.zeros(n)
        for i in range(n):
            y[i] = -g * x[i] + (x[i - d] if i >= d else 0.0) + (g * y[i - d] if i >= d else 0.0)
        x = y
    return x


def windows(h, rate):
    t, ned = profile(h, rate)
    return [float(ned[(t >= a) & (t < b)].mean()) for a, b in WINDOWS]


def main():
    root = Path(sys.argv[1])
    cascade = None
    print(f"{'preset':<20}" + "".join(f"{f'{int(a*1000)}-{int(b*1000)} ms':>16}" for a, b in WINDOWS)
          + "   today -> with input diffusion")
    for ir in sorted(root.glob("*/ir.wav")):
        h, rate = read_wav(ir)
        if cascade is None:
            cascade = allpass_cascade(int(0.25 * rate), rate)
        size = 1 << int(np.ceil(np.log2(len(h) + len(cascade))))
        diffused = np.fft.irfft(np.fft.rfft(h, size) * np.fft.rfft(cascade, size), size)[: len(h)]
        before, after = windows(h, rate), windows(diffused, rate)
        print(f"{ir.parent.name:<20}" + "".join(f"{b:>8.2f} -> {a:<5.2f}" for b, a in zip(before, after)))


if __name__ == "__main__":
    main()
