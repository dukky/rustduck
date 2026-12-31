#!/usr/bin/env python3
"""Sums behind docs/small-ideas-2026-12-31.md. Stdlib, one core, no games.
  1 prior   how large are our small search ideas really? (single tests of 18 to 30 December)
  2 screen  how many on/off switches does one tune bear?
  3 drop    what does it cost to drop the weak ones afterwards?
  4 last    what the merged tune of 31 December is worth, and what its three switches could show
Noise: 171 Elo/sqrt(games) (our matches; process review of 30 December)."""
import math, random
SD = 171.0
# name, Elo, half width of the 95% interval; one line an idea, timed result where there is one. Nets, speed, time use and repeats left out.
T = [("follow-up history", 1.2, 3.95), ("eval-change history", 0.8, 6.4), ("correction by last two moves", 0.9, 3.75),
 ("late evasions reduced (60+0.6)", -0.6, 4.25), ("losing checks not extended", -2.0, 6.45), ("reverse futility follows history", 1.0, 3.85),
 ("double singular (60+0.6)", 6.1, 4.8), ("child value corrected", -1.9, 6.4), ("correction bound", 0.2, 4.55), ("table age", -6.6, 8.85),
 ("fail-high reduction", -1.1, 5.65), ("correction by threatened pieces", -4.0, 7.9), ("passer pushes kept", -1.3, 5.9),
 ("passer pushes kept, second form", 1.1, 5.25), ("margin by node type", -1.1, 5.75), ("two-ply history rebuilt", 0.6, 4.25),
 ("quiet checks in quiescence", -0.9, 5.75), ("slow refutation", 2.4, 5.75), ("credit for table cutoffs", 1.9, 5.7),
 ("instant refutations", 0.7, 5.8), ("eval margins in reductions (60+0.6)", 1.3, 4.35), ("child's table entry", -4.8, 5.85),
 ("late quiets by child's entry", -11.7, 4.6), ("stale entry, 200k and 100k pooled", 2.3, 3.2), ("one ply less at PV", 2.4, 5.65),
 ("capture history 64", -3.6, 5.65), ("triple extension", -0.6, 4.07), ("hindsight", -2.3, 5.55), ("null move by gap", 1.1, 2.45),
 ("late move pruning deeper (60+0.6)", -0.9, 3.95), ("table capture in ProbCut", -2.1, 4.4), ("improving by static value", -3.1, 5.5),
 ("pawn history rebuilt", -14.5, 12.5), ("checks earlier", -30.1, 16.75), ("capture history in quiescence", -3.7, 7.45)]

def ml(t):
    best = None
    for i in range(-40, 21):
        for j in range(0, 61):
            m, s = i / 10, j / 10
            l = sum(-0.5 * math.log(s * s + (h / 1.96) ** 2) - 0.5 * (e - m) ** 2 / (s * s + (h / 1.96) ** 2) for _, e, h in t)
            if best is None or l > best[0]: best = (l, m, s)
    ok_s = [j / 10 for j in range(0, 61) if max(sum(-0.5 * math.log((j/10) ** 2 + (h / 1.96) ** 2) - 0.5 * (e - i/10) ** 2 / ((j/10) ** 2 + (h / 1.96) ** 2) for _, e, h in t) for i in range(-40, 21)) > best[0] - 1.92]
    return best[1], best[2], min(ok_s), max(ok_s)

def prior():
    m, s, lo, hi = ml(T); print(f"1. all {len(T)} ideas: mean {m:+.1f}, true spread {s:.1f} [{lo}, {hi}]")
    q = [x for x in T if x[1] > -10]; m, s, lo, hi = ml(q)
    print(f"   without the three clear losers ({len(q)}): mean {m:+.1f}, true spread {s:.1f} [{lo}, {hi}]")
    print(f"   point estimates above 0: {sum(e > 0 for _, e, _ in T)} of {len(T)}")
    for s0 in (1.0, 1.5):
        print(f"   expected value given its test, prior mean -0.3, spread {s0}:")
        for n, e, h in sorted(T, key=lambda x: -x[1])[:14]:
            v = (h / 1.96) ** 2; w = s0 * s0 / (s0 * s0 + v); print(f"      {n:38s} {-0.3 + w * (e + 0.3):+.1f} ± {math.sqrt(w * v):.1f}")

def screen(rng, k, games, m, s, bar, inter=0.0, reps=4000):
    """All k switches at both ends in random signs, in one match against itself; keep if the estimate > bar. Pair effects N(0, inter)."""
    se = SD / math.sqrt(games)      # effect on - off: each game shows +-e, so its error is that of one match of all games
    tot = bad = kept = 0.0; out = []
    for _ in range(reps):
        e = [rng.gauss(m, s) for _ in range(k)]
        keep = [i for i in range(k) if rng.gauss(e[i], se) > bar]
        g = sum(e[i] for i in keep)
        # an effect is read with the others half on: pairs inside the kept set come out right, pairs of a kept and a dropped rule are read with half their effect too much
        g += rng.gauss(0, inter * math.sqrt(len(keep) * (k - len(keep))) / 2)
        out.append(g); kept += len(keep); bad += sum(e[i] < 0 for i in keep)
    a = sum(out) / reps; sd = math.sqrt(sum((x - a) ** 2 for x in out) / reps)
    return a, sd, kept / reps, bad / reps, sum(x < 0 for x in out) / reps

def screens():
    rng = random.Random(1)
    print("2. switches played on/off in the games of the tune; kept if the estimate is above +0.5")
    print("   prior (mean, spread)  switches  games    gain ±sd   kept  of them truly below 0   total below 0")
    for m, s in ((-0.3, 1.0), (-0.3, 1.5), (-1.0, 1.5)):
        for games in (25000, 50000):
            for k in (3, 6, 12, 20, 30):
                a, sd, kept, bad, neg = screen(rng, k, games, m, s, 0.5, 0.5)
                print(f"   {m:+.1f}, {s:.1f}   {k:12d} {games:8d}   {a:+5.1f} ±{sd:.1f}  {kept:5.1f} {bad:8.1f} {100*neg:18.0f}%")
    print("   the same ideas tested one by one at the same total of 50,000 games, kept above +0.5 (prior -0.3, 1.5):")
    for k in (6, 12, 20):
        se = SD / math.sqrt(50000 / k); g = 0
        for _ in range(4000 * k):
            e = rng.gauss(-0.3, 1.5); g += e if rng.gauss(e, se) > 0.5 else 0
        print(f"      {k} ideas, {50000 // k} games each: {g / 4000:+.1f}")
    print("   all switched on untested, 12 ideas: %+.1f" % (12 * -0.3))
    # a switch that wanders in an ordinary tune instead (start = on, dose 0 to 1, c_end = 0.25 of the dose, r_end 0.002)
    C = 800 / math.log(10); K = 3125; R = V = 0.0
    for n in range(1, K + 1):
        ck = (K / n) ** 0.101; r = 0.002 * ((1.1 * K) / (0.1 * K + n)) ** 0.602 / ck ** 2
        R += 16 * r * ck * ck; V += 16 * (r * ck * 0.5) ** 2
    for e in (1, 2, 3):
        print(f"   ordinary tune, c = a quarter of the dose: a rule worth {e:+d} moves {R * (0.5 * e) / C:.2f} c by its worth, {math.sqrt(V):.2f} c by chance: z {R * 0.5 * e / C / math.sqrt(V):.2f}; at both ends z {e / (SD / math.sqrt(50000)):.2f}")

def drop():
    rng = random.Random(2)
    print("3. twelve switches, 50,000 games: total kept by the bar (prior -0.3, 1.5; a kept rule costs 0.2 in upkeep)")
    for bar in (-0.5, 0, 0.5, 1.0, 1.5):
        a, sd, kept, bad, neg = screen(rng, 12, 50000, -0.3, 1.5, bar)
        print(f"   bar {bar:+.1f}: {a:+.1f} in games, {a - 0.2 * kept:+.1f} after upkeep, {kept:.1f} kept, {bad:.1f} below 0")

def last():
    v = (5.15 / 1.96) ** 2
    pm = 1.8 + (2.7 + 2.4 - 3.6) * 0.4; pv = 1.6 ** 2 + 1.5 ** 2
    w = pv / (pv + v)
    print(f"4. before the match: forecast +1.8 for the moves, about {pm-1.8:+.1f} for the three switches: {pm:+.1f} ± {math.sqrt(pv):.1f} (1 sd); measured +8.9 ± {math.sqrt(v):.1f}; together {pm + w * (8.9 - pm):+.1f} ± {math.sqrt(w * v):.1f}")
    z = [-3.78,-.6,2.36,1.05,-3.25,1.48,-.5,-.53,.96,-.53,-1.03,-.13,.47,-1.62,-.26,2.6,-1.15,-2.37,1.32,-.32,-.87]
    print(f"   its 21 z values: mean square {sum(x*x for x in z)/21:.2f} (chance 1), {sum(abs(x) > 1.96 for x in z)} beyond 1.96, {sum(abs(x) < 1 for x in z)} under 1")


# the first bundle of the document: name, pooled earlier test (None = never played), half width
B = [("QuietSumOrder", None, 0), ("FollowupOrderPct", 2.2, 3.4), ("EvalHistMul16", 3.3, 4.2), ("TtCutCreditPct", 1.9, 5.7),
 ("LmpDeepStep", 1.4, 1.45), ("LmpImprovingPct", 2.0, 4.65), ("LmrTtCapture1024", 1.2, 3.2), ("LmrSlowRefute1024", 2.4, 5.75),
 ("LmrEvasion", 2.0, 2.95), ("LmrChildCorrected", -1.9, 6.4), ("NmpGapDiv", 1.1, 2.45), ("RfpHistMul", 1.0, 3.85), ("CorrWeightPair", 0.9, 3.75), ("RfpOppWorse", None, 0)]
def bundle():
    rng = random.Random(3); se = SD / math.sqrt(50000)
    print(f"5. the first bundle, {len(B)} rules, 50,000 games (error of each rule {se:.2f}, one sd)")
    for m, s in ((-0.3, 1.0), (0.0, 0.7), (-0.3, 1.5)):
        post = []
        for n, e, h in B:
            if e is None: post.append((m, s)); continue
            v = (h / 1.96) ** 2; w = s * s / (s * s + v); post.append((m + w * (e - m), math.sqrt(w * v)))
        tot = []; blind = sum(a for a, _ in post)
        for _ in range(20000):
            t = 0; k = 0
            for a, b in post:
                x = rng.gauss(a, b)
                if rng.gauss(x, se) > 0.5: t += x; k += 1
            tot.append(t + rng.gauss(0, 0.5 * math.sqrt(k * (len(B) - k)) / 2))
        tot.sort(); q = lambda f: tot[int(f * len(tot))]
        print(f"   prior {m:+.1f}, {s}: all on without the screen {blind:+.1f}; screened {sum(tot)/len(tot):+.1f}, 95% of cases {q(.025):+.1f} to {q(.975):+.1f}; rule by rule " + ", ".join(f"{n} {a:+.1f}" for (n, _, _), (a, _) in zip(B, post)))
    # a small net arm that joins several cheap changes
    print("6. one 1/10 net arm, 8,000 games: error of the match 1.9, of the seed 2.5 (one sd), together %.1f" % math.hypot(SD / math.sqrt(8000), 2.5))
    e = math.hypot(SD / math.sqrt(8000), 2.5)
    for bar in (0, 3, 5):
        print(f"   bar {bar:+d}: passes if truly 0 / +3 / +5 / +8: " + " / ".join(f"{100 * 0.5 * math.erfc((bar - t) / e / math.sqrt(2)):.0f}%" for t in (0, 3, 5, 8)))
prior(); screens(); drop(); last(); bundle()
