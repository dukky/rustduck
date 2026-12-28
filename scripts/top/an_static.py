#!/usr/bin/env python3
"""Section 2: static evaluations against game results and against the judges. an_static.py T80.tsv.gz DIR [JUDGE_DIR]"""
import glob, gzip, json, math, random, re, sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chesslib import phase_of


def sig(x): return 1 / (1 + math.exp(-max(-40, min(40, x))))


def fit(ev, tg, loss, lo=20, hi=6000):
    f = lambda lk: sum(loss(sig(e / math.exp(lk)), t) for e, t in zip(ev, tg))
    lo, hi, g = math.log(lo), math.log(hi), (math.sqrt(5) - 1) / 2
    for _ in range(26):
        a, b = hi - g * (hi - lo), lo + g * (hi - lo)
        if f(a) < f(b): hi = b
        else: lo = a
    return math.exp((lo + hi) / 2)


def ll(p, t):
    p = min(1 - 1e-6, max(1e-6, p)); return -(t * math.log(p) + (1 - t) * math.log(1 - p))


def sq(p, t): return (p - t) ** 2


def load(d, name, eng):
    fs = sorted(glob.glob(f"{d}/**/{name}.{eng}.*.txt.gz", recursive=True), key=lambda f: int(f.split(".")[-3]))
    fs = [f for f in fs if re.fullmatch(re.escape(f"{name}.{eng}") + r"\.\d+\.txt\.gz", os.path.basename(f))]
    return [l for f in fs for l in gzip.open(f, "rt").read().splitlines()]


def boot(rows, reps=1000, seed=1):
    """rows: (game, a, b): mean a, mean b, mean difference with its interval by game."""
    g = {}
    for k, a, b in rows:
        x = g.setdefault(k, [0, 0.0, 0.0]); x[0] += 1; x[1] += a; x[2] += b
    v = list(g.values()); rng = random.Random(seed); n = sum(x[0] for x in v)
    ds = []
    for _ in range(reps):
        s = rng.choices(v, k=len(v)); ds.append(sum(x[1] - x[2] for x in s) / sum(x[0] for x in s))
    ds.sort()
    return sum(x[1] for x in v) / n, sum(x[2] for x in v) / n, ds[int(.025 * reps)], ds[int(.975 * reps)], n


ENG = ["rd11", "stockfish-19", "gaia-4.5.2", "triumviratus-9.0", "incipit-0.7.0", "clover-9.1", "plentychess-8.0.0", "obsidian-16.0", "rd-dec13", "rd-dec11", "rd-nov5"]
if __name__ == "__main__":
    pos = [l.split("\t") for l in gzip.open(sys.argv[1], "rt").read().splitlines()]
    d = sys.argv[2]
    quiet = [l.split() for l in load(d, "t80", "quiet")]
    assert len(quiet) == len(pos), (len(quiet), len(pos))
    ph = lambda x: "opening" if x >= 18 else "middlegame" if x >= 8 else "endgame"
    test = lambda g: (int(g) * 2654435761) % 1000 >= 500
    for mode in ("", ".d1"):
        E = {e: load(d, "t80", e + mode) for e in ENG}
        E = {e: v for e, v in E.items() if len(v) == len(pos)}
        idx = [i for i, q in enumerate(quiet) if q[1] == "0" and q[2] == "0" and all(v[i] != "-" for v in E.values())]
        fi, te = [i for i in idx if not test(pos[i][0])][::3], [i for i in idx if test(pos[i][0])]
        K = {e: fit([float(v[i]) for i in fi], [float(pos[i][2]) for i in fi], ll) for e, v in E.items()}
        print(f"\n## {'static' if not mode else 'depth 1'}: {len(idx)} quiet positions, {len(te)} in the test half")
        print("scale against results:", {e: round(k, 1) for e, k in K.items()})
        json.dump(K, open(f"{d}/scales{mode}.json", "w"))
        L = {e: {i: ll(sig(float(v[i]) / K[e]), float(pos[i][2])) for i in te} for e, v in E.items()}
        sel = [("all", lambda i: True)] + [(p, lambda i, p=p: ph(phase_of(pos[i][1])) == p) for p in ("opening", "middlegame", "endgame")] + \
              [(n, lambda i, a=a, b=b: a <= abs(int(pos[i][3])) < b) for n, a, b in (("stored score < 50", 0, 50), ("50 to 149", 50, 150), ("150 to 399", 150, 400), ("400 and more", 400, 10 ** 6))]
        print("| log-loss, lower is better; difference from Rustduck 1.1 | " + " | ".join(n for n, _ in sel) + " |")
        subs = [[i for i in te if f(i)] for _, f in sel]
        print("| positions | " + " | ".join(str(len(s)) for s in subs) + " |")
        print("| Rustduck 1.1 | " + " | ".join(f"{sum(L['rd11'][i] for i in s) / len(s):.4f}" for s in subs) + " |")
        for e in E:
            if e == "rd11": continue
            c = []
            for s in subs:
                a, b, lo, hi, n = boot([(pos[i][0], L[e][i], L["rd11"][i]) for i in s], 1000 if len(s) < 200000 else 300)
                c.append(f"{a - b:+.4f} [{lo:+.4f}, {hi:+.4f}]")
            print(f"| {e} | " + " | ".join(c) + " |")
