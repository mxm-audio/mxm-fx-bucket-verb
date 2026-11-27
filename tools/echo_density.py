"""Each preset's echo density, from the wet impulse responses `bucket_verb_preset_renders` writes
(`<data>/<preset>/ir.wav`): how soon its reflections fuse into a diffuse tail.

The normalized echo density of Abel & Huang, *A simple, robust measure of reverberation echo density*
(AES 129th Convention, 2006): in a sliding window, the share of samples further from zero than the
window's standard deviation, divided by what a Gaussian gives, erfc(1/sqrt 2) = 0.3173, averaged
at the onset (0-50 ms, where a slap is heard, P9), early (50-300 ms) and in the tail (0.3-1 s) from
the first arrival. Render noiseless (the chips' `silence_noise`), so the chips' hiss cannot pass for
diffusion; where a render has its noise, a `floor.wav` beside its `ir.wav` (the same settings, silence
in) is its floor, and only windows standing 30 dB over it are counted. Near 1 the tail is diffuse, a noise; well under 1 it is separate echoes, as a comb or a slapback is. Measured on
the sum of the two outputs, from the first sample over the threshold, before the chips' noise floor.

    python3 tools/echo_density.py --noiseless tools/data/presets

**The mode is explicit**: `--noiseless` says every `ir.wav` was rendered with the chips' noise off
(`bucket_verb_preset_renders`, `bucket_verb_density_sweep`, `bucket_verb_diffusion_sweep` all are);
without it an `ir.wav` with no `floor.wav` beside it is refused, never measured with its hiss.
"""

import math
import sys
from pathlib import Path

import numpy as np

WINDOW_S = 0.020
HOP_S = 0.005
GAUSSIAN = math.erfc(1 / math.sqrt(2))


def read_wav(path):
    data = Path(path).read_bytes()
    i, fmt, raw = 12, None, None
    while i + 8 <= len(data):
        cid, size = data[i:i + 4], int.from_bytes(data[i + 4:i + 8], "little")
        body = data[i + 8:i + 8 + size]
        if cid == b"fmt ":
            fmt = body
        elif cid == b"data":
            raw = body
        i += 8 + size + (size & 1)
    channels, rate = int.from_bytes(fmt[2:4], "little"), int.from_bytes(fmt[4:8], "little")
    x = np.frombuffer(raw, dtype="<f4").reshape(-1, channels).astype(np.float64)
    return x.sum(axis=1), rate


FLOOR_MARGIN_DB = 30.0
WINDOWS = [("onset, 0-50 ms", 0.0, 0.05), ("early, 50-300 ms", 0.05, 0.30), ("tail, 0.3-1 s", 0.30, 1.0)]


def profile(h, rate, floor=0.0):
    """The echo density over time, from the first arrival: (times in s, densities), each window
    standing at least `FLOOR_MARGIN_DB` over `floor`, an RMS."""
    start = int(np.argmax(np.abs(h) > 1e-4 * np.abs(h).max()))
    h = h[start:]
    w, hop = int(WINDOW_S * rate), int(HOP_S * rate)
    times, ned = [], []
    for a in range(0, len(h) - w, hop):
        seg = h[a:a + w]
        sd = seg.std()
        # A window with nothing in it, or under the floor's margin, has no density: skipped, so a
        # quiet gap between sparse echoes does not end the profile before the next arrives.
        if sd <= 0 or sd < floor * 10 ** (FLOOR_MARGIN_DB / 20):
            continue
        ned.append(np.mean(np.abs(seg) > sd) / GAUSSIAN)
        times.append((a + w / 2) / rate)
    return np.array(times), np.array(ned)


def main():
    args = [a for a in sys.argv[1:] if a != "--noiseless"]
    noiseless = len(args) < len(sys.argv) - 1
    root = Path(args[0])
    rows = []
    for ir in sorted(root.glob("*/ir.wav")):
        h, rate = read_wav(ir)
        floor_wav = ir.parent / "floor.wav"
        floor = 0.0
        if floor_wav.exists():
            f, _ = read_wav(floor_wav)
            floor = float(np.sqrt(np.mean(f ** 2)))
        elif not noiseless:
            sys.exit(f"{ir}: no floor.wav beside it; pass --noiseless if it was rendered noiseless")
        t, ned = profile(h, rate, floor)
        means = []
        for _, a, b in WINDOWS:
            part = ned[(t >= a) & (t < b)]
            means.append(float(part.mean()) if len(part) else float("nan"))
        rows.append((ir.parent.name, *means))
    order = [l.split("\t")[0] for l in (root / "settings.tsv").read_text(encoding="utf-8").splitlines()[1:] if l]
    rows.sort(key=lambda r: order.index(r[0]) if r[0] in order else 999)
    width = max(20, max(len(r[0]) for r in rows) + 2)
    print(f"{'preset':<{width}}" + "".join(f"{name:>18}" for name, _, _ in WINDOWS))
    for name, *means in rows:
        print(f"{name:<{width}}" + "".join(f"{m:>18.2f}" for m in means))


if __name__ == "__main__":
    main()
