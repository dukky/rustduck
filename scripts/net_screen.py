#!/usr/bin/env python3
"""Does a net's loss predict its games? Fits Elo on a measure over all pairs of our nets that have both (docs/archive/net-screen-2026-12-22.md).

    net_screen.py <metrics.tsv> [measure ...]      metrics.tsv: output of tools/net-screen/metrics.rs
Model: Elo(a - b) = slope * (m_a - m_b) + q_a - q_b + game noise; q ~ N(0, quirk^2) is what a net is worth beyond the measure, so pairs
that share a net are correlated. The measure's own sampling error (100 blocks of positions) goes in on the other side.
Maximum likelihood; intervals are 95% profile likelihood.
"""
import math, os, random, sys

# dev, base, Elo, 95% half-width, games, nodes/1000, samples in the final stage/1e9, series
PAIRS = [l.split() for l in """
ctlB ctlA -0.07 5.4 4992 200 6 ablation
arm0 ctlA -47.3 20.8 384 200 6 ablation
arm1 ctlA -5.6 7.3 2688 200 6 ablation
arm2 ctlA -5.2 7.5 2688 200 6 ablation
arm3 ctlA -6.0 7.2 2688 200 6 ablation
arm5 ctlA 16.9 11.3 1152 200 12 ablation
arm8 ctlA 6.7 7.4 2688 200 6 ablation
kb16 ctlA 5.8 3.3 12740 200 6 ablation
l1w ctlA 15.9 11.9 1048 200 6 ablation
B A -39.5 22.8 400 200 7.6 block
H A 31.8 18.3 428 200 7.6 block
S0 A 2.9 10.9 1200 200 7.6 block
R1 A 0.0 11.0 1200 200 7.6 block
R2 A 3.2 11.0 1200 200 7.6 block
R3 A 4.3 10.6 1200 200 7.6 block
R4 A 5.8 10.8 1200 200 7.6 block
R5 A 4.6 11.2 1200 200 7.6 block
W2 A 22.1 16.9 450 200 7.6 block
W4 A 17.1 13.6 650 200 7.6 block
LS A -1.3 12.9 800 200 7.6 block
LR A -10.9 18.0 350 200 7.6 block
W1 A 6.1 11.1 1200 200 7.6 block
W3 A 1.5 10.8 1200 200 7.6 block
W6 A 47.8 27.6 200 200 7.6 block
W2s2 A 14.2 11.4 1150 200 7.6 block
A2 A 6.7 10.4 1200 200 7.6 block
T3 ctl13 28.7 17.0 474 200 6 t80
T2 ctl13 -12.5 18.3 500 200 6 t80
T3w T3 1.2 10.6 1202 200 6 t80
fA g13 9.1 7.3 2798 200 8.5 full
fC fA 45.8 22.8 252 200 34 full
fB fA 9.9 7.9 2254 200 17 full
g15 fC 9.3 7.4 2500 200 68 full
gD fC 5.3 3.9 9100 200 34 full
g16 g15 -5.4 11.6 1100 200 68 full
g17 g15 11.0 8.8 1700 200 68 full
g18 g15 14.3 11.0 1190 200 68 full
g19 g15 11.2 8.9 1830 200 68 full
g20 g15 -4.8 11.3 1020 200 68 full
W2 g15 -46.0 23.3 300 200 68 full
Sdistill Sraw -8.2 12.9 900 200 8 full
h1536-s1 h1024-s1 32.9 8.7 2000 200 2.3 1/30
h1536-s1 h1536-s2 -4.0 8.0 2000 200 2.3 1/30
e4-s1 h1536-s1 6.6 8.5 2000 200 2.3 1/30
e4-s2 h1536-s2 6.1 8.4 2000 200 2.3 1/30
e2-s1 h1536-s1 6.6 8.4 2000 200 2.3 1/30
e2-s2 h1536-s2 6.8 8.2 2000 200 2.3 1/30
kb32-s1 h1536-s1 3.1 8.3 2000 200 2.3 1/30
kb32-s2 h1536-s2 -3.7 8.2 2000 200 2.3 1/30
s4-s1 h1536-s1 6.4 8.3 2000 200 2.3 1/30
s4-s2 h1536-s2 20.9 8.3 2000 200 2.3 1/30
s4-s1 e4-s1 3.1 8.5 2000 200 2.3 1/30
s4-s2 e4-s2 3.8 8.7 2000 200 2.3 1/30
t80only h1536-s1 -27.7 8.6 2000 200 2.3 1/30
ownonly h1536-s1 -15.0 8.7 2000 200 2.3 1/30
mixg15 h1536-s1 -5.6 8.1 2000 200 2.3 1/30
schB schA -4.2 8.1 2000 200 3.4 1/30
schC schB 30.8 8.3 2000 200 3.4 1/30
schD schA 27.7 8.4 2000 200 2.3 1/30
ws0 l05 -13.4 8.2 2002 200 6.8 1/10
len15 l05 18.1 8.2 2002 200 10.2 1/10
sub102 l05 -19.5 8.3 2000 200 6.8 1/10
l5-s1 ctl-s1 -1.8 6.1 4000 100 6.8 1/10
q4-s1 ctl-s1 6.1 6.2 4006 100 6.8 1/10
""".strip().split("\n")]
# arms that change what the net is trained to say (data mix, result weight, position filter, teacher), not only its shape, length or seed
TARGET = {("arm2", "ctlA"), ("arm8", "ctlA"), ("W1", "A"), ("W2", "A"), ("W3", "A"), ("W4", "A"), ("W6", "A"), ("W2s2", "A"), ("LS", "A"),
          ("LR", "A"), ("T3", "ctl13"), ("T2", "ctl13"), ("T3w", "T3"), ("fA", "g13"), ("g15", "fC"), ("gD", "fC"), ("g16", "g15"), ("g17", "g15"),
          ("g18", "g15"), ("g19", "g15"), ("g20", "g15"), ("W2", "g15"), ("Sdistill", "Sraw"), ("t80only", "h1536-s1"), ("ownonly", "h1536-s1"),
          ("mixg15", "h1536-s1"), ("ws0", "l05")}
PAIRS = [(a, b, float(e), float(h) / 1.96, int(n), float(sm), s) for a, b, e, h, n, _, sm, s in PAIRS]
JUDGE = ("1/30", "1/10")


def load(path):
    t = {}
    for l in open(path):
        net, m, v = l.rstrip("\n").split("\t")
        t[net, m] = [tuple(map(float, x.split(":"))) for x in v.split()]
    return t


def both(t):
    """Adds own.t80: the mean of the scaled losses on val-g19 and T80 March."""
    for net, m in list(t):
        if m == "g19.scaled" and (net, "t80.scaled") in t:
            n = [sum(w for _, w in t[net, k]) for k in ("g19.scaled", "t80.scaled")]
            t[net, "own+t80"] = [(x[0] / n[0] + y[0] / n[1], x[1] / n[0] + y[1] / n[1]) for x, y in zip(t[net, m], t[net, "t80.scaled"])]


def diff(t, m, a, b):
    """m_a - m_b and its jackknife error over blocks (same positions, so paired)."""
    A, B = t[a, m], t[b, m]
    s = [sum(x[i] for x in v) for v in (A, B) for i in (0, 1)]
    full = s[0] / s[1] - s[2] / s[3]
    k = [((s[0] - x[0]) / (s[1] - x[1]) - (s[2] - y[0]) / (s[3] - y[1])) for x, y in zip(A, B)]
    n = len(k); mean = sum(k) / n
    return full, math.sqrt((n - 1) / n * sum((x - mean) ** 2 for x in k))


def chol(V):
    n = len(V); L = [[0.0] * n for _ in V]
    for i in range(n):
        for j in range(i + 1):
            s = V[i][j] - sum(L[i][k] * L[j][k] for k in range(j))
            L[i][j] = math.sqrt(s) if i == j else s / L[j][j]
    return L


def loglik(P, b, q):
    """P: (a, b, y, se, x, sx). Pairs that share no net, even through others, are independent: one block each (faster)."""
    of = {}
    for p in P:
        x, y = of.setdefault(p[0], {p[0]}), of.setdefault(p[1], {p[1]})
        if x is not y:
            x |= y
            for n in y: of[n] = x
    g = {}
    for p in P: g.setdefault(id(of[p[0]]), []).append(p)
    return sum(blocklik(p, b, q) for p in g.values())


def blocklik(P, b, q):
    V = [[q * q * ((p[0] == r[0]) + (p[1] == r[1]) - (p[0] == r[1]) - (p[1] == r[0])) + (i == j) * (p[3] ** 2 + (b * p[5]) ** 2)
          for j, r in enumerate(P)] for i, p in enumerate(P)]
    L = chol(V); z = []
    for i, p in enumerate(P):
        z.append((p[2] - b * p[4] - sum(L[i][k] * z[k] for k in range(i))) / L[i][i])
    return -sum(math.log(L[i][i]) for i in range(len(P))) - 0.5 * sum(x * x for x in z)


def golden(f, a, b, tol):
    while b - a > tol:
        x, y = b - 0.618 * (b - a), a + 0.618 * (b - a)
        if f(x) > f(y): b = y
        else: a = x
    return (a + b) / 2


def fit(P):
    """slope, quirk, log-likelihood, slope interval, quirk interval."""
    s = math.sqrt(sum(p[4] ** 2 for p in P) / len(P))
    top = 60 / s
    qa = lambda b: golden(lambda q: loglik(P, b, q), 0, 20, 0.1)
    b = golden(lambda b: loglik(P, b, qa(b)), -top, top, top / 1500)
    q = qa(b); ll = loglik(P, b, q)
    def edge(f, inside, out):
        if ll - f(out) < 1.92: return out
        for _ in range(12):
            m = (inside + out) / 2
            if ll - f(m) < 1.92: inside = m
            else: out = m
        return inside
    fb = lambda b: loglik(P, b, qa(b))
    fq = lambda q: loglik(P, golden(lambda b: loglik(P, b, q), -top, top, top / 300), q)
    return b, q, ll, (edge(fb, b, b - top), edge(fb, b, b + top)), (edge(fq, q, 0.0), edge(fq, q, 30.0))


def rows(t, m, keep=lambda p: True):
    return [(p[0], p[1], p[2], p[3]) + diff(t, m, p[0], p[1]) for p in PAIRS if keep(p) and (p[0], m) in t and (p[1], m) in t]


def show(name, P):
    b, q, ll, ci, qi = fit(P)
    print(f"{name:15s} pairs {len(P):3d}  Elo per 0.00001 less: {-b * 1e-5:+.2f} [{-ci[1] * 1e-5:+.2f}, {-ci[0] * 1e-5:+.2f}]  quirk of one net "
          f"{q:4.1f} [{qi[0]:.1f}, {qi[1]:.1f}]  logL {ll:7.1f}")
    return b, q, ll


def table(t, ms):
    print("| net | against | series | games | " + " | ".join(ms) + " | Elo |\n|" + "---|" * (5 + len(ms)))
    for a, b, e, se, n, _, s in PAIRS:
        if (a, ms[0]) in t and (b, ms[0]) in t:
            c = [f"{1e5 * d:+.1f} +-{196e3 * x:.1f}" for d, x in (diff(t, m, a, b) for m in ms)]
            print(f"| {a} | {b} | {s} | {n} | " + " | ".join(c) + f" | {e:+.1f} +-{1.96 * se:.1f} |")


def main():
    t = load(sys.argv[1])
    both(t)
    ms = sys.argv[2:] or sorted({k[1] for k in t})
    choose, judge = (lambda p: p[6] not in JUDGE), (lambda p: p[6] in JUDGE)
    print("Units: loss in 0.00001. Table (difference +-95%):")
    table(t, ["g19.loss", "g13.loss", "t80.loss"])
    print("\nAll pairs"); [show(m, rows(t, m)) for m in ms]
    print("\nWithout matches under 1,000 games"); [show(m, rows(t, m, lambda p: p[4] >= 1000)) for m in ("g19.loss", "g13.loss", "t80.loss") if m in ms]
    kind = lambda want: lambda p: ((p[0], p[1]) in TARGET) == want
    print("\nSame data and target (shape, length, seed, amount of data)"); [show(m, rows(t, m, kind(False))) for m in ms]
    print("\nChanged data or target"); [show(m, rows(t, m, kind(True))) for m in ms]
    print("\nChoosing pairs"); F = {m: show(m, rows(t, m, choose)) for m in ms}
    print("\nJudging pairs, slope and quirk from the choosing pairs, then their own fit")
    for m in ms:
        P = rows(t, m, judge)
        print(f"  carried over {loglik(P, F[m][0], F[m][1]):7.2f}  ", end=""); show(m, P)
    best = max(ms, key=lambda m: F[m][2])
    J = {m: loglik(rows(t, m, judge), F[m][0], F[m][1]) for m in ms}
    print(f"\nChosen: {best}; on the judging pairs {J[best] - J.get('g19.loss', float('nan')):+.2f} log-likelihood against g19.loss (needs +2)")
    if len(ms) > 3:
        rng, P0 = random.Random(1), {m: rows(t, m, choose) for m in ms}
        n, hit = len(P0[best]), 0
        for _ in range(200):          # the same shuffle and signs for every measure keeps their correlation
            o = list(range(n)); rng.shuffle(o); g = [rng.choice((-1, 1)) for _ in o]
            top = -1e9
            for m in ms:
                P = [p[:4] + (g[i] * P0[m][o[i]][4], P0[m][o[i]][5]) for i, p in enumerate(P0[m])]
                q, r = F[m][1], 60 / math.sqrt(sum(p[4] ** 2 for p in P) / n)
                b = golden(lambda b: loglik(P, b, q), -r, r, r / 300)
                top = max(top, loglik(P, b, q))
            hit += top >= F[best][2]
        print(f"Best of {len(ms)} measures on shuffled pairs reaches the chosen one's fit in {hit} of 200 shuffles")


if __name__ == "__main__":
    main()
