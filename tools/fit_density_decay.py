"""P9c's decay law, fitted (ops' `plans/plan-mxm-fx-bucket-verb.md`, P9c): from
`bucket_verb_density_decay fit`'s readings, each Density share's effective loop-allpass delay, the
number `Room::control` sets each line's gain from (the share is the knob times `DENSITY_TOP`).

Each case's 500 Hz T30 at a Density is read against its twin at Density 0, the same room, so the
room's own small errors cancel. A line of loop delay L with a loop allpass of delay M whose gain was
set from a delay S (the room's reading, whatever law was in force) decays per lap by the twin's
factor times `10^(−3·(S − L)/T)`, over a lap that acts as `L + a·M`:

    3·(L + a·M) / T_d = 3·L / T_0 + 3·(S − L) / T

so each case gives its own `a`, the blend's loss counted in it; the law takes the median per
Density. Cases whose gain the ceiling held (`held`) are left out: their gain is not the law's. The
two lines are averaged, since Jot's rule decays them at one rate.

    python3 tools/fit_density_decay.py tools/data/density-decay-fit.tsv
"""

import csv
import sys

DENSITY_TOP = 0.9  # room::DENSITY_TOP: the share Density's top sends through the loop allpass


def main():
    rows = list(csv.DictReader(open(sys.argv[1]), delimiter="\t"))
    key = lambda r: (r["size_ms"], r["ratio"], r["couple"], r["decay_s"])
    usable = lambda r: r["t30_s"] != "none" and r["held"] == "false"
    twin = {key(r): float(r["t30_s"]) for r in rows if r["density"] == "0" and usable(r)}
    by = {}
    for r in rows:
        # The knob's position, and the share the room takes of it (`room::DENSITY_TOP`), which the
        # law is a table of.
        d = round(float(r["density"]) * DENSITY_TOP, 4)
        if d == 0 or not usable(r) or key(r) not in twin:
            continue
        l = (float(r["line_a"]) + float(r["line_b"])) / 2
        m = (float(r["allpass_a"]) + float(r["allpass_b"])) / 2
        s = (float(r["set_a"]) + float(r["set_b"])) / 2
        share = max(float(r["allpass_a"]) / float(r["line_a"]), float(r["allpass_b"]) / float(r["line_b"]))
        t_d, t_0, t = float(r["t30_s"]), twin[key(r)], float(r["decay_s"])
        a = (t_d * (3 * l / t_0 + 3 * (s - l) / t) / 3 - l) / m
        by.setdefault(d, []).append((a, l, m, s, t_d, t_0, t, share, r))
    print("share\ta (median)\ta, 10-90 %\tcases\tT/T0 with the median a: median, 5 %, 95 %, worst")
    fits = {}
    for d in sorted(by):
        cases = sorted(by[d], key=lambda c: c[0])
        n = len(cases)
        a = cases[n // 2][0]
        fits[d] = a
        # With the law's delay at the median: what each case would read against its twin.
        after = sorted((((l + a_t * m) / (l + a * m * t_0 / t), r) for a_t, l, m, s, t_d, t_0, t, _, r in cases), key=lambda x: x[0])
        v = [x for x, _ in after]
        worst, w = max(after, key=lambda x: abs(x[0] - 1))
        print(f"{d}\t{a:.3f}\t{cases[n // 10][0]:.2f}..{cases[9 * n // 10][0]:.2f}\t{n}\t{v[n // 2]:.3f}, "
              f"{v[n // 20]:.3f}, {v[-1 - n // 20]:.3f}, {worst:.3f} (size {w['size_ms']} ratio "
              f"{float(w['ratio']):.2f} couple {w['couple']} decay {w['decay_s']})")
        held = [(share, a_t) for a_t, *_, share, _ in cases if share > 0.1150]
        if held:
            print(f"\theld allpasses (share over 0.115): {len(held)}, their a median "
                  f"{sorted(x for _, x in held)[len(held) // 2]:.2f} at shares {min(x for x, _ in held):.3f}..{max(x for x, _ in held):.3f}")
    print("\nfitted a:", {d: round(a, 3) for d, a in fits.items()})


if __name__ == "__main__":
    main()
