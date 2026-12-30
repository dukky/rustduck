#!/usr/bin/env python3
"""Checks behind docs/literature-process-2026-12-30.md. Python stdlib only, one core, no games.

  process_sims.py forecast   what our five finished or running tunes predict about themselves
  process_sims.py curvature  how much Elo one step c costs (fit to pairs of tunes)
  process_sims.py calibrate  is the forecast right on simulated tunes?
  process_sims.py design     tune length and step size
  process_sims.py gates      Elo merged per game under different acceptance rules
  process_sims.py proxies    what a cheap measure is worth, in games
  process_sims.py all

Model. One Elo of loss is L*x^2 per parameter, x = distance from the optimum in units of c_end. OpenBench moves
x by r_k*c_k*(wins-losses)*sign after 16 games. Theory: M. Van den Bergh, spsa_simul, doc/theoretical_basis.pdf.
Tune data: OpenBench's public digest, /api/spsa/<id>/digest/. The 164 file was read at the end of that tune.
"""
import csv, math, os, random, sys

HERE = os.path.dirname(os.path.abspath(__file__))
C = 800 / math.log(10)          # Elo per unit of (wins-losses)/games, near 0
SG = 0.5                        # sd of wins-losses per game: 174 Elo/sqrt(N); our tests give 170 (60+0.6) to 180 (10+0.1)
SE1 = 171.0                     # Elo standard error at 60+0.6 is SE1/sqrt(games), median of 40 queue tests
TUNES = {                       # planned iterations, played iterations, result of the tuned point, where
    "139": (1500, 1254, "+10.5 [6.2, 14.9] at 60+0.6, +2.4 [-1.6, 6.4] at 10+0.1"),
    "162": (1500, 1500, "+2.9 [0.5, 5.2] at 60+0.6, blended with a GPU tune"),
    "164": (1200, 1200, "-9.5 [-16.5, -2.6] at 60+0.6; base changed between tune and gate"),
    "217": (1500, 1500, "+0.7 [-2.0, 3.5] at 60+0.6"),
    "225-at-1172": (3125, 1172, "running"),
}

def schedule(K, r_end, upto=None, cmul=1.0):
    A = 0.1 * K
    for k in range(1, (upto or K) + 1):
        ck = cmul * (K / k) ** 0.101
        yield ck, r_end * ((A + K) / (A + k)) ** 0.602 * cmul ** 2 / ck ** 2

def totals(K, r_end, upto=None, cmul=1.0, games=16):
    """R: how far a unit gradient pushes. V: variance of the pure random walk. Both in c_end units."""
    R = V = 0.0
    for ck, r in schedule(K, r_end, upto, cmul):
        R += games * r * ck * ck
        V += games * (r * ck * SG) ** 2
    return R, V

def load(name):
    K, upto, _ = TUNES[name]
    out = {}
    with open(os.path.join(HERE, f"tune-{name}.csv")) as f:
        for row in csv.DictReader(f):
            R, V = totals(K, float(row["R_end"]), upto)
            out[row["Name"]] = ((float(row["Curr"]) - float(row["Start"])) / float(row["C_end"]), R, V)
    return out

def forecast(moves):
    """Elo gain of the tuned point from the tune's own moves; the part chance alone would show is taken off."""
    g = var = 0.0
    zz = []
    for d, R, V in moves:
        k, z2 = V * C / (2 * R), d * d / V
        g += k * (z2 - 1)
        var += k * k * (2 + 4 * max(0.0, z2 - 1))
        zz.append(z2)
    return sum(zz) / len(zz), g, math.sqrt(var)

def cmd_forecast():
    print("tune          params     Q   forecast at the tune's own time control   measured")
    for n in TUNES:
        q, g, s = forecast(load(n).values())
        print(f"{n:12s} {len(load(n)):5d} {q:7.2f}   {g:+5.1f} [{g-1.96*s:+.1f}, {g+1.96*s:+.1f}]{'':18s} {TUNES[n][2]}")
    for a, b, what in (("217", "225-at-1172", "same start, same net, different games"),
                       ("139", "162", "one after the other, same net")):
        A, B = load(a), load(b)
        ks = [k for k in A if k in B]
        zz = sum(A[k][0] * B[k][0] / math.sqrt(A[k][2] * B[k][2]) for k in ks)
        g = sum(A[k][0] * B[k][0] * C / (2 * B[k][1]) for k in ks)
        s = math.sqrt(sum((A[k][0] * C / (2 * B[k][1])) ** 2 * B[k][2] for k in ks))
        print(f"{a} and {b} ({what}): {len(ks)} shared, sum of z*z' {zz:.1f} (chance 0 +- {math.sqrt(len(ks)):.1f});"
              f" the second tune's gradient values the first one's point at {g:+.1f} +- {1.96*s:.1f} Elo, first order")

def cmd_curvature():
    pairs = [("139", "162", True), ("217", "225-at-1172", False)]
    data = {n: load(n) for p in pairs for n in p[:2]}
    def nll(p, L, s):
        a, b, seq = p
        t = 0.0
        for k in data[a]:
            if k not in data[b]:
                continue
            d1, R1, V1 = data[a][k]
            d2, R2, V2 = data[b][k]
            p1, p2 = (1 - math.exp(-4 * R * L / C) for R in (R1, R2))
            v1, v2 = (V * (1 - math.exp(-8 * R * L / C)) / (8 * R * L / C) for V, R in ((V1, R1), (V2, R2)))
            s11 = p1 * p1 * s * s + v1
            if seq:
                s22, s12 = p2 * p2 * ((1 - p1) ** 2 * s * s + v1) + v2, p2 * ((1 - p1) * p1 * s * s - v1)
            else:
                s22, s12 = p2 * p2 * s * s + v2, p1 * p2 * s * s
            det = s11 * s22 - s12 * s12
            t += 0.5 * math.log(det) + 0.5 * (s22 * d1 * d1 - 2 * s12 * d1 * d2 + s11 * d2 * d2) / det
        return t
    grid = [0.1 * 1.12 ** i for i in range(45)]
    rows = []
    for L in (0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.75, 0.9, 1.0, 1.25, 1.5, 2.0, 3.0):
        fits = [min((nll(p, L, s), s) for s in grid) for p in pairs]
        rows.append((sum(f[0] for f in fits), L, [f[1] for f in fits]))
    best = min(rows)
    print("L = Elo lost per parameter one c away from its optimum (same for all, a simplification)")
    for t, L, ss in rows:
        print(f"  L={L:4.2f}  worse than best by {t-best[0]:5.2f}{'  (inside 95%)' if t-best[0] < 1.92 else '':14s}"
              f" Elo available per parameter: {L*ss[0]**2:.2f} (24 Dec), {L*ss[1]**2:.2f} (29 Dec)")

def tune_once(rng, d, L, s, K, r_end, cmul=1.0, quart=0.0):
    """One simulated tune; returns (true gain, own forecast). quart: share of the loss at 2c that is not quadratic."""
    R, V = totals(K, r_end, None, cmul)
    gain, moves = 0.0, []
    x0s = [rng.gauss(0, s) for _ in range(d)]
    Ls = [L * math.exp(rng.gauss(0, 0.6) - 0.18) for _ in range(d)]
    steps = SCHED.setdefault((K, r_end, cmul), list(schedule(K, r_end, None, cmul)))
    f = lambda x, l: l * (x * x * (1 - quart) + quart * x ** 4 / 4)
    for x0, l in zip(x0s, Ls):
        x = x0
        for ck, r in steps:
            diff = f(x - ck, l) - f(x + ck, l)            # Elo of x+ck over x-ck
            x += r * ck * rng.gauss(16 * diff / C, 4 * SG)
        gain += f(x0, l) - f(x, l)
        moves.append((x - x0, R, V))
    return gain, forecast(moves)[1]
SCHED = {}

def cmd_calibrate():
    rng = random.Random(1)
    print("17 parameters, 24,000 games, our settings; 200 tunes a row")
    print("Elo available   true gain (sd)   forecast (sd)   error sd   tunes with forecast > 1: true gain")
    for L, s in ((0.75, 0.0), (0.75, 0.3), (0.75, 0.53), (0.75, 0.95), (0.3, 1.5), (2.0, 0.6)):
        t = [tune_once(rng, 17, L, s, 1500, 0.002) for _ in range(200)]
        m = lambda v: sum(v) / len(v)
        sd = lambda v: math.sqrt(sum((x - m(v)) ** 2 for x in v) / (len(v) - 1))
        g, h = [a for a, _ in t], [b for _, b in t]
        big = [a for a, b in t if b > 1]
        print(f"  {17*L*s*s:5.1f} (L {L})   {m(g):+5.1f} ({sd(g):.1f})      {m(h):+5.1f} ({sd(h):.1f})      {sd([a-b for a, b in t]):.1f}"
              f"        {len(big):3d}: {m(big) if big else float('nan'):+.1f}")

def exact(d, L, s, K, r_end, cmul=1.0):
    """Expected gain, quadratic loss, equal L (closed form of the linear recursion)."""
    m, v = 1.0, 0.0
    for ck, r in schedule(K, r_end, None, cmul):
        a = 1 - 16 * r * ck * ck * 4 * L / C
        m, v = m * a, v * a * a + 16 * (r * ck * SG) ** 2
    return d * L * (s * s * (1 - m * m) - v)

def cmd_design():
    L = 0.75
    for label, d, s in (("small change before (as on 29 Dec), 4.2 Elo available", 20, 0.53),
                        ("large change before (as on 24 Dec), 13.5 Elo available", 20, 0.95)):
        print(label + ": expected gain in Elo")
        print("  games      today   c x1.5   c x2   c x1.5, best r   c x2, best r   today's c, best r")
        for games in (12000, 24000, 50000, 100000):
            K = games // 16
            best = lambda cm: max((exact(d, L, s, K, r, cm), r) for r in (.00025, .0005, .00075, .001, .0015, .002, .003, .004, .006))
            b1, b15, b2 = best(1), best(1.5), best(2)
            print(f"  {games:6d}     {exact(d,L,s,K,.002):+5.1f}   {exact(d,L,s,K,.002,1.5):+5.1f}   {exact(d,L,s,K,.002,2):+5.1f}"
                  f"      {b15[0]:+5.1f} ({b15[1]:g})  {b2[0]:+5.1f} ({b2[1]:g})   {b1[0]:+5.1f} ({b1[1]:g})")
    rng = random.Random(2)
    print("same, 24,000 games, 13.5 available, loss half fourth-power at 2c (150 tunes each):")
    for cm, r in ((1, .002), (1.5, .0015), (2, .001)):
        g = [tune_once(rng, 20, L, .95, 1500, r, cm, 0.5)[0] for _ in range(150)]
        print(f"  c x{cm}, r {r}: {sum(g)/len(g):+.1f}")
    print("check before the first tune with a wider step: random corners at +-2c against the centre, 20 parameters:")
    print("  " + ", ".join(f"L {l}: {-80*l:+.0f}" for l in (0.3, 0.75, 1.3)) + "; 2,000 games give +-7.6")
    print("how sure we are of L matters: 24,000 games, 13.5 available, today against c x1.5 with r 0.0015")
    for L2 in (0.3, 0.75, 1.3):
        s2 = math.sqrt(13.5 / 20 / L2)
        print(f"  L {L2}: {exact(20,L2,s2,1500,.002):+.1f} against {exact(20,L2,s2,1500,.0015,1.5):+.1f}")

def waves(cap):
    n, w = 0, 216
    while n < cap:
        step = min(w, cap - n)
        n += step
        yield step
        w = min(w * 2, 864)

def run_gate(rng, e, rule, mu, tau):
    """Plays waves; returns (merged, games)."""
    n, tot = 0, 0.0
    kind, cap = rule[0], rule[1]
    for w in waves(cap):
        tot += rng.gauss(e * w, SE1 * math.sqrt(w))
        n += w
        m, v = tot / n, SE1 * SE1 / n
        if kind == "sprt":
            e0, e1, B = rule[2], rule[3], rule[4]
            llr = (e1 - e0) * (2 * m - e0 - e1) / (2 * v)
            if llr >= B: return True, n
            if llr <= -B: return False, n
        elif kind == "two" and n >= 2000 and n - w < 2000 and m < rule[2]: return False, n
        elif kind == "bayes":                        # stop on the posterior: (kind, cap, drop below, accept above)
            pv = 1 / (1 / tau ** 2 + 1 / v)
            pm = pv * (mu / tau ** 2 + m / v)
            p = 0.5 * math.erfc(-pm / math.sqrt(2 * pv))
            if p < rule[2]: return False, n
            if p > rule[3]: return True, n
    if kind == "sprt":
        if rule[5]: return m >= 2 and m - 1.96 * math.sqrt(v) > 0, n
        return False, n
    if kind in ("fixed", "two"): return m > rule[-1], n
    return pm > 0, n

def cmd_gates():
    rng = random.Random(3)
    B = math.log(19)
    rules = [("today: SPRT [0,5], cap 19,656, cap rule", ("sprt", 19656, 0, 5, B, True)),
             ("SPRT [0,5] at 10% errors, same cap", ("sprt", 19656, 0, 5, math.log(9), True)),
             ("SPRT [0,10] to 8,000", ("sprt", 8000, 0, 10, B, True)),
             ("fixed 4,000, merge if above 0", ("fixed", 4000, 0)),
             ("fixed 4,000, merge if above +1", ("fixed", 4000, 1)),
             ("drop below 0 at 2,000, else 6,000, merge if above +1", ("two", 6000, 0, 1)),
             ("posterior: drop < 30%, merge > 95%, cap 6,000", ("bayes", 6000, .30, .95)),
             ("posterior: drop < 25%, merge > 95%, cap 10,000", ("bayes", 10000, .25, .95)),
             ("posterior: drop < 15%, merge > 97.5%, cap 19,656", ("bayes", 19656, .15, .975)),
             ("merge without a test", ("fixed", 1, -1e9))]
    # expected-SE stress: true effects at 60+0.6
    for label, mu, tau, N in (("ordinary search ideas, true effect N(-0.5, 2.5)", -0.5, 2.5, 6000),
                              ("ordinary search ideas, wider, N(-0.5, 3.5)", -0.5, 3.5, 6000),
                              ("poorer ideas, N(-1.5, 2.5)", -1.5, 2.5, 6000),
                              ("tuned points that forecast about +2: N(1.8, 1.8)", 1.8, 1.8, 6000),
                              ("the same, but 1 in 5 is broken (-6): judged as N(1.8, 1.8)", 1.8, 1.8, 6000)):
        print(label)
        print("  rule                                                 merged  mean games  Elo per try  Elo/100k games  same, less 0.3 a merge  merges below 0  below -3")
        for name, rule in rules:
            if name.startswith("merge without") and mu < 0: continue
            g = tot = nm = bad = worse = 0
            for _ in range(N):
                e = rng.gauss(mu, tau)
                if "broken" in label and rng.random() < 0.2: e = rng.gauss(-6, 2)
                ok, n = run_gate(rng, e, rule, mu, tau)
                g += n
                if ok: tot += e; nm += 1; bad += e < 0; worse += e < -3
            per = f"{tot/g*1e5:8.2f}        {(tot-0.3*nm)/g*1e5:8.2f}    " if g > N * 10 else "       -               -    "
            print(f"  {name:52s} {nm/N:5.0%}  {g/N:9.0f}   {tot/N:+8.2f}   {per}        {bad/max(nm,1):5.0%}          {worse/max(nm,1):4.0%}")

def cmd_proxies():
    print("A proxy that predicts Elo with scatter s says as much as (174/s)^2 games; r is its correlation with Elo")
    print("among candidates whose true gains have sd 3 (search) or 10 (nets), and 'lift' the mean true gain above")
    print("average of the best 1 in 4 it picks.")
    tests = (("validation loss, shape/length/data-amount nets", 3.8), ("validation loss, data-mix and target nets", 7.2),
             ("wrong side of the bound (M2), held out, before fixes", 8.7), ("validation loss, 30 mixed net pairs, held out", 19.4),
             ("order of sibling moves", 25.9), ("loss a move, 4,250 positions (+-56)", 28.6), ("2,000 games at 60+0.6", 3.8),
             ("move regret, 3,000 positions", 50.0))
    for name, s in tests:
        r3, r10 = 3 / math.hypot(3, s), 10 / math.hypot(10, s)
        print(f"  {name:52s} s {s:5.1f}  games {(174/s)**2:6.0f}   sd 3: r {r3:.2f} lift {1.27*3*r3:+.1f}   sd 10: r {r10:.2f} lift {1.27*10*r10:+.1f}")

def main():
    cmds = dict(forecast=cmd_forecast, curvature=cmd_curvature, calibrate=cmd_calibrate, design=cmd_design, gates=cmd_gates, proxies=cmd_proxies)
    a = sys.argv[1] if len(sys.argv) > 1 else "all"
    if a != "all" and a not in cmds: sys.exit(__doc__)
    for n, f in cmds.items():
        if a in (n, "all"):
            print(f"== {n}"); f(); print()
main()
