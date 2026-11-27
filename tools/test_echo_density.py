"""The echo density's own check: a window with nothing in it is skipped, never the end of the profile,
so a quiet gap between sparse echoes does not hide the arrivals after it (found by review,
2026-11-27).

    python3 tools/test_echo_density.py
"""

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import echo_density  # noqa: E402


def main():
    rate = 48_000
    rng = np.random.default_rng(1)
    h = np.zeros(rate)
    # A 30 ms burst, 370 ms of exact zeros, then half a second of noise.
    h[: int(0.03 * rate)] = rng.standard_normal(int(0.03 * rate))
    h[int(0.40 * rate) : int(0.90 * rate)] = 0.5 * rng.standard_normal(int(0.50 * rate))
    t, ned = echo_density.profile(h, rate)
    assert t[-1] > 0.85, f"the profile stopped at {t[-1]:.3f} s, before the second arrival"
    tail = ned[(t >= 0.3) & (t < 1.0)]
    assert len(tail) and abs(tail.mean() - 1.0) < 0.1, f"the tail reads {tail.mean():.2f}, not noise"
    print(f"ok: {len(t)} windows to {t[-1]:.3f} s, the tail {tail.mean():.2f}")


if __name__ == "__main__":
    main()
