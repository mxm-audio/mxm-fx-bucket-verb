"""Each preset's echo density, from the wet impulse responses `bucket_verb_preset_renders` writes
(`<data>/<preset>/ir.wav`): how soon its reflections fuse into a diffuse tail.

The normalized echo density of Abel & Huang, *A simple, robust measure of reverberation echo density*
(AES 129th Convention, 2006): in a sliding window, the share of samples further from zero than the
window's standard deviation, divided by what a Gaussian gives, erfc(1/sqrt 2) = 0.3173, averaged
early (50-300 ms) and in the tail (0.3-1 s) from the first arrival. Near 1 the tail is diffuse, a noise; well under 1 it is separate echoes, as a comb or a slapback is. Measured on
the sum of the two outputs, from the first sample over the threshold, before the chips' noise floor.

    python3 tools/echo_density.py tools/data/presets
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


def profile(h, rate):
    """The echo density over time, from the first arrival: (times in s, densities)."""
    start = int(np.argmax(np.abs(h) > 1e-4 * np.abs(h).max()))
    h = h[start:]
    w, hop = int(WINDOW_S * rate), int(HOP_S * rate)
    times, ned = [], []
    for a in range(0, len(h) - w, hop):
        seg = h[a:a + w]
        sd = seg.std()
        if sd <= 0:
            break
        ned.append(np.mean(np.abs(seg) > sd) / GAUSSIAN)
        times.append((a + w / 2) / rate)
    return np.array(times), np.array(ned)


def main():
    root = Path(sys.argv[1])
    rows = []
    for ir in sorted(root.glob("*/ir.wav")):
        h, rate = read_wav(ir)
        t, ned = profile(h, rate)
        early = ned[(t >= 0.05) & (t < 0.30)]
        tail = ned[(t >= 0.30) & (t < 1.0)]
        rows.append((ir.parent.name, float(early.mean()) if len(early) else 0.0,
                     float(tail.mean()) if len(tail) else 0.0))
    order = [l.split("\t")[0] for l in (root / "settings.tsv").read_text(encoding="utf-8").splitlines()[1:] if l]
    rows.sort(key=lambda r: order.index(r[0]) if r[0] in order else 999)
    print(f"{'preset':<20}{'early, 50-300 ms':>18}{'tail, 0.3-1 s':>15}")
    for name, early, tail in rows:
        print(f"{name:<20}{early:>18.2f}{tail:>15.2f}")


if __name__ == "__main__":
    main()
