#!/usr/bin/env python3
"""Tune a package of small search rules, each fully on or fully off, inside one OpenBench SPSA tune.

  rules_tune.py inputs --engine ./rustduck [--check]   print the "SPSA Inputs" (starting values from the engine)
  rules_tune.py form --engine ./rustduck --commit SHA --bench N [--check]   the whole form for /tune/new/, as JSON
  rules_tune.py read ID [--save FILE]                  fetch a tune's public pages, print the effect of every rule
  rules_tune.py read --file FILE                       the same from a saved file
  rules_tune.py simulate [--reps N]                    the whole procedure offline: what 50,000 games find
Python standard library only. The rules: src/switches.rs. Why: docs/small-ideas-2026-12-31.md, sections b and f.

HOW A RULE IS PLAYED FULLY ON OR OFF
OpenBench plays each block of 16 games (8 pairs) between value + C and value - C, the sign drawn for each parameter
and block, and then adds R * C * (wins - losses) * sign to the value. For a switch (option 0 to 1000, on from 500):
    start 500, C_end 500, R_end 0.00002, Alpha 1e-9, Gamma 1e-9 (0 is refused), type int.
One engine of the pair has the rule on, the other off, in every game. The value moves 0.01 a net win, so by under
60 in any tune we play; the ends stay on their sides of 500 whatever the value, its rounding and its clipping do.
Alpha and Gamma near 0 keep C and R the same from the first block to the last. So nothing is lost and exactly
    S = (value - start) / 0.01 = sum over blocks of sign * (wins - losses),   a whole number,
    effect of the rule (on minus off) = 347.4 * S / games   Elo.
Ordinary numbers in the same games take small steps as always. Their R_end is 0.0034: constant, it moves a value as
far, with as much noise, as 0.002 does with the usual Alpha 0.602 and Gamma 0.101.

WHAT THE SERVER STORES (seen on the public pages of tunes 217 and 225, 31 Dec)
Every parameter's present value to four digits (/api/spsa/ID/digest/), and per machine the counts of the five pair
results (/api/workload/ID/results/). NOT the results of single pairs or blocks with their settings. The sums above
are therefore all there is, and all that is needed: they are the effect of each rule, and the pair counts give the
error. PGNs, if uploaded, do not name the options either.

THE ERROR, AND WHAT CANNOT BE SEEN
sd(S)^2 = sum over pairs of (wins - losses)^2, plus what the other rules' effects add, since 8 pairs share one
setting (small unless a rule is very bad: see the check). At 50,000 games +-0.77 Elo (one sd) for every rule.
The two engines of a pair are mirror images: where one has rules A and B, the other has neither. An interaction w
of two rules then shows up as w/2 in the effect of each and can never be told apart, from single results neither.
An effect is that of the rule with every other rule half on.

HOW TO START: CHECKLIST.md beside this file.
"""
import argparse, json, math, random, re, subprocess, sys, urllib.request

SERVER = "https://openbench.duk.im"
ELO = 800 / math.log(10)            # Elo per (wins - losses) / games, near 0
HALF, R_SWITCH, R_NUMBER = 500, 0.00002, 0.0034
PAIRS = 8                           # per point
BAR = 0.5                           # a rule is kept from this estimate up
PRIOR = (-0.3, 0.8, 10)             # forecast: mean and spread of small rules, and as how many rules that belief counts

# Switch, group. Of a group at most so many are kept: they share one decision.
RULES = [("OnLmpDeep", ""), ("OnLmrEvasion", ""), ("OnFollowup", "order"), ("OnEvalHist", "order"), ("OnNmpGap", ""),
         ("OnLmrTtCapture", ""), ("OnLmpImproving", ""), ("OnLmrSlowRefute", ""), ("OnTtCutCredit", "order"),
         ("OnCorrPair", ""), ("OnRfpHist", "margin"), ("OnLmrChildCorr", ""), ("OnQuietSum", "order"), ("OnRfpOppWorse", "margin")]
AT_MOST = {"order": 2, "margin": 1}
# Reserve, not in the inputs: OnLowPly (acts at about 1 in 1,000 nodes, fewer the longer the search).
RECHECK = ["OnLmrPvNode", "OnCaptureWin"]   # merged on 31 Dec with nothing speaking for them: out if below 0 again
# Name, min, max, C. The start is the engine's own. Not here, because rules in the same games move them:
# LmpLimitD1 and D3 (OnLmpDeep, OnLmpImproving), NmpBase1024 (OnNmpGap), HistoryBonusMul (the "order" group). Nor
# AspirationWidenMul: 2 is a whole number, so any step plays 1 in half the games, which costs 32% more nodes.
NUMBERS = [("ReverseFutilityMarginD1", 10, 120, 10), ("RazorMarginD1", 20, 300, 25), ("RazorMarginD2", 50, 500, 45),
           ("NmpEvalMargin", 0, 60, 6), ("CorrScalePct", 40, 180, 20), ("CorrBonusDepthDiv", 2, 12, 1),
           ("AspirationWindow", 10, 50, 4), ("LmrPriority1024", 0, 2048, 250),
           ("LmrChildEval1024", 0, 2048, 220), ("LmrTableBase", -900, 400, 80), ("StaleIirGap", 3, 12, 1),
           ("NmpGapDiv", 50, 400, 40),      # acts only in the engine that has OnNmpGap, one of each pair
           # 2 January: the singular values and the hash slack, which an audit found still where they first stood
           ("SeMarginPerDepth16", 8, 96, 4), ("SeDoubleMargin", 10, 120, 6), ("SeTtDepthSlack", 0, 8, 1)]


# ---- Inputs ----------------------------------------------------------------

def engine_options(engine):
    out = subprocess.run([engine], input="uci\nquit\n", text=True, capture_output=True, timeout=60).stdout
    return {m[1]: tuple(map(int, m.groups()[1:])) for m in
            re.finditer(r"^option name (\S+) type spin default (-?\d+) min (-?\d+) max (-?\d+)$", out, re.M)}

def inputs(engine, check):
    options, lines = engine_options(engine), []
    for name in [r for r, _ in RULES] + RECHECK + ["OnNothing"] + ["OnHalfSpeed"] * check:
        if name not in options:
            sys.exit(f"{name} is not listed by {engine}: not a build with the tune feature?")
        if options[name][1:] != (0, 2 * HALF):
            sys.exit(f"{name} has the range {options[name][1:]}")
        lines.append(f"{name}, int, {HALF}, 0, {2 * HALF}, {HALF}, {R_SWITCH:.5f}")
    for name, lo, hi, c in NUMBERS:
        start, least, most = options[name]
        if not (least <= lo <= start <= hi <= most):
            sys.exit(f"{name}: start {start} or range {lo} to {hi} does not fit the engine's {least} to {most}")
        lines.append(f"{name}, int, {start}, {lo}, {hi}, {c}, {R_NUMBER}")
    return lines


def form(engine, commit, bench, check):
    """The fields of the server's "Create Tune" page, as tune 225 had them apart from Alpha, Gamma and the inputs."""
    text = ("512-game check of the rule tune: OnHalfSpeed must read -110 to -30, OnNothing about 0. Information only." if check else
            "14 small rules and 2 re-checks, each fully on against fully off, with 12 ordinary numbers; 50,000 games at 20+0.2. "
            "Read with tune/rules-1231/rules_tune.py read, not from the values. One candidate, one match of 4,000 games at 60+0.6.")
    return {
        "dev_engine": "Rustduck", "dev_repo": "https://github.com/dukky/rustduck", "dev_branch": commit, "dev_bench": str(bench),
        "dev_network": "", "dev_options": "Threads=1 Hash=256", "dev_time_control": "20.0+0.2",
        "spsa_reporting_type": "BATCHED", "spsa_distribution_type": "MULTIPLE", "spsa_inputs": "\r\n".join(inputs(engine, check)),
        "spsa_alpha": "1e-9", "spsa_gamma": "1e-9", "spsa_A_ratio": "0.1", "spsa_iterations": "32" if check else "3125",
        "spsa_pairs_per": str(PAIRS), "book_name": "UHO_Lichess_4852_v1.epd", "upload_pgns": "FALSE", "workload_size": "8",
        "priority": "5" if check else "-2", "throughput": "1000", "info": text, "syzygy_wdl": "DISABLED", "syzygy_adj": "DISABLED",
        "win_adj": "movecount=3 score=600", "draw_adj": "movenumber=40 movecount=8 score=10", "scale_method": "BASE",
        "scale_nps": "490000", "isa_regex": "", "uarch_regex": ""}


# ---- Reading a tune --------------------------------------------------------

def fetch(number):
    get = lambda path: urllib.request.urlopen(f"{SERVER}/api/{path}/", timeout=30).read().decode()
    return {"id": number, "digest": get(f"spsa/{number}/digest"), "results": json.loads(get(f"workload/{number}/results"))["results"]}

def sums(digest):
    """name -> (S, C, start, value)"""
    out = {}
    for line in digest.strip().splitlines()[1:]:
        name, value, start, _, _, _, c_end, _, r_end = line.split(",")
        # The page rounds R to four digits; the two we use are told apart by the kind of parameter.
        c = float(c_end)
        r = R_SWITCH if name.startswith("On") else R_NUMBER
        if not name.startswith("On") and abs(float(r_end) - R_NUMBER) > 1e-4:
            sys.exit(f"{name}: R_end {r_end}, expected {R_NUMBER}")
        out[name] = ((float(value) - float(start)) / (r * c), c, float(start), float(value))
    return out

def evaluate(tuned, pairs, rules=RULES, recheck=RECHECK):
    """pairs: counts of the pair results -2, -1, 0, 1, 2 (wins - losses). Returns name -> (Elo, error), kept, forecast, its error."""
    n = sum(pairs)
    games, own = 2 * n, sum(c * (i - 2) ** 2 for i, c in enumerate(pairs))
    effect = {k: ELO * v[0] / games for k, v in tuned.items()}
    plain = ELO * math.sqrt(own) / games
    # A block's 8 pairs share the other parameters' effects.
    shared = {k: e * e - plain * plain for k, e in effect.items()}
    total = sum(shared.values())
    error = {k: ELO / games * math.sqrt(own + n * (PAIRS - 1) * (2 / ELO) ** 2 * max(0.0, total - shared[k])) for k in tuned}
    kept, groups = [], {}
    for name, group in sorted(rules, key=lambda r: -effect.get(r[0], -99)):
        if effect.get(name, -99) >= BAR and groups.get(group, 0) < AT_MOST.get(group, 99):
            kept.append(name)
            groups[group] = groups.get(group, 0) + 1
    # The kept ones were chosen for reading high, so each is pulled to the mean of all, by as much as the scatter of
    # the readings says. Taking out a re-checked rule that reads below 0 counts as a gain.
    seen, (centre, wide, weight) = [effect[r] for r, _ in rules if r in effect], PRIOR
    centre = (sum(seen) + weight * centre) / (len(seen) + weight)
    var = (sum((e - centre) ** 2 - plain ** 2 for e in seen) + weight * wide ** 2) / (len(seen) + weight)
    var = max(var, 0.01)
    worth = lambda k: centre + (effect[k] - centre) * var / (var + error[k] ** 2)
    out = [k for k in recheck if effect.get(k, 0) < 0]
    spread = math.sqrt(sum(1 / (1 / var + 1 / error[k] ** 2) for k in kept + out))
    return {k: (effect[k], error[k]) for k in tuned}, kept, sum(map(worth, kept)) - sum(map(worth, out)), spread

def report(data):
    tuned = sums(data["digest"])
    rows = data["results"]
    pairs = [sum(r[k] for r in rows) for k in ("LL", "LD", "DD", "DW", "WW")]
    faults = {k: sum(r[k] for r in rows) for k in ("crashes", "timeloss")}
    result, kept, forecast, spread = evaluate(tuned, pairs)
    print(f"tune {data['id']}: {2 * sum(pairs):,} games, pairs {pairs}, crashes {faults['crashes']}, time losses {faults['timeloss']}")
    print(f"{'rule':16s} on minus off, Elo (95%)        z")
    known = [r for r, _ in RULES]
    broken = 0
    for name, (e, s) in sorted(result.items(), key=lambda kv: -kv[1][0]):
        if not name.startswith("On"):
            continue
        whole = abs(tuned[name][0] - round(tuned[name][0])) < 0.02
        broken += not whole
        what = ("KEEP" if name in kept else "group full" if e >= BAR else "drop") if name in known else \
               ("take out" if e < 0 else "stays") if name in RECHECK else \
               ("should read -110 to -30" if name == "OnHalfSpeed" else "does nothing: should read 0")
        odd = name != "OnHalfSpeed" and abs(e / s) > 3.5 and 2 * sum(pairs) < 2000 or name == "OnNothing" and abs(e / s) > 3
        print(f"{name:16s} {e:+6.2f} [{e - 1.96 * s:+6.2f}, {e + 1.96 * s:+6.2f}]   {e / s:+5.1f}  {what}{'  ?!' if odd else ''}{'' if whole else '  SUM NOT WHOLE'}")
    if broken:
        print("Some sums are not whole numbers: Alpha, Gamma, C or R were not as in the inputs. Nothing above counts.")
    numbers = [(k, v) for k, v in tuned.items() if not k.startswith("On")]
    if numbers:
        print("\nnumber                    start    now    Elo of + C over - C     z")
        for k, (_, c, start, value) in numbers:
            e, s = result[k]
            print(f"{k:24s} {start:6g} {value:7.1f}   {e:+5.2f} ± {s:.2f}           {e / s:+5.1f}")
    print(f"\nkept: {', '.join(kept) or 'none'}")
    print(f"forecast for the rules, readings pulled to their mean: {forecast:+.1f} ± {spread:.1f} Elo (one sd)")


# ---- Offline ---------------------------------------------------------------

# Pair results of tune 225 (50,000 games at 20+0.2), made symmetric.
P_TWO, P_ONE = 0.0035, 0.232

def play(rng, effects, blocks):
    """One tune as the server and its workers play it. `effects`: name -> Elo between the two ends."""
    names, worth = list(effects), list(effects.values())
    s, pairs = [0] * len(names), [0] * 5
    for _ in range(blocks):
        bits = rng.getrandbits(len(names))
        signs = [1 if bits >> i & 1 else -1 for i in range(len(names))]
        d = sum(f * e for f, e in zip(signs, worth)) / ELO       # shift of the chance of a won pair
        d = max(-P_ONE, min(P_ONE, d))
        cuts = (P_TWO, P_TWO + P_ONE - d, 1 - P_TWO - P_ONE - d, 1 - P_TWO)
        w = 0
        for _ in range(PAIRS):
            u = rng.random()
            i = (u > cuts[0]) + (u > cuts[1]) + (u > cuts[2]) + (u > cuts[3])
            pairs[i] += 1
            w += i - 2
        for i, f in enumerate(signs):
            s[i] += f * w
    # As the page prints it: the value moves by R * C a net win and has four digits.
    digest = ["Name,Curr,Start,Min,Max,C,C_end,R,R_end"]
    for name, total in zip(names, s):
        c, r = (HALF, R_SWITCH) if name.startswith("On") else (10, R_NUMBER)
        digest.append(f"{name},{100 + total * r * c:.4f},100,0,1000,{c:.4f},{c:.4f},{r:.4f},{r:.4f}")
    return "\n".join(digest), pairs

def world(rng, mean, spread, mixing):
    """True effects. Any two rules mix by N(0, mixing); two good ones of a group share half of the smaller gain."""
    names = [r for r, _ in RULES] + RECHECK
    own = {n: rng.gauss(mean, spread) for n in names}
    group = dict(RULES)
    mix = {}
    for i, a in enumerate(names):
        for b in names[i + 1:]:
            w = rng.gauss(0, mixing)
            if group.get(a) and group.get(a) == group.get(b):
                w -= 0.5 * max(0.0, min(own[a], own[b]))
            mix[a, b] = w
    return own, mix

def value(chosen, own, mix):
    return sum(own[a] for a in chosen) + sum(w for (a, b), w in mix.items() if a in chosen and b in chosen)

def simulate(reps):
    rng = random.Random(1231)
    mean = lambda v: sum(v) / len(v)
    sd = lambda v: math.sqrt(sum((x - mean(v)) ** 2 for x in v) / (len(v) - 1))
    print("A. The check: 512 games, one rule that halves the speed (-60), all others drawn with spread 1.")
    seen, false, bad = [], 0, 0
    for _ in range(4 * reps):
        own, mix = world(rng, -0.3, 1.0, 0.2)
        effects = {**{k: v for k, v in own.items()}, "OnNothing": 0.0, "OnHalfSpeed": -60.0}
        digest, pairs = play(rng, effects, 32)
        result = evaluate(sums(digest), pairs)[0]
        seen.append(result["OnHalfSpeed"][0])
        bad += not -110 <= seen[-1] <= -30
        false += any(abs(e / s) > 3.5 for k, (e, s) in result.items() if k != "OnHalfSpeed")
    print(f"   it reads {mean(seen):+.0f} ± {sd(seen):.0f} (one sd); outside -110 to -30 in {100 * bad / len(seen):.1f}%; another rule marked in {100 * false / len(seen):.1f}%")
    seen = []
    for _ in range(4 * reps):
        digest, pairs = play(rng, {"OnHalfSpeed": 0.0, "OnNothing": 0.0}, 32)
        seen.append(evaluate(sums(digest), pairs)[0]["OnHalfSpeed"][0])
    print(f"   if the options never reached the engine it would read 0 ± {sd(seen):.0f}, inside the window in {100 * mean([-110 <= x <= -30 for x in seen]):.1f}%")
    print("\nB. 50,000 games: 14 rules, 2 re-checks, a rule that does nothing, 12 numbers whose ends differ by N(0, 1.5) Elo.")
    print("   Good rules of one group share half; any two rules mix by N(0, mix). 'gain' = true value of what is switched on.")
    print("   mean, spread, mix   error: said, real   kept  of them bad   gain ± sd    below 0   forecast   after the match*   all on   one by one**")
    for m, s, mixing in ((-0.3, 0.0, 0.0), (-0.3, 0.5, 0.2), (-0.3, 1.0, 0.2), (-0.3, 1.5, 0.2), (0.0, 1.0, 0.2), (-0.3, 1.0, 0.5)):
        gain, cast, kept_n, bad_n, off, said, final, blind, single = ([] for _ in range(9))
        for _ in range(reps):
            own, mix = world(rng, m, s, mixing)
            read = {a: own[a] + sum(w for p, w in mix.items() if a in p) / 2 for a in own}
            effects = {**read, "OnNothing": 0.0, **{n: rng.gauss(0, 1.5) for n, *_ in NUMBERS}}
            digest, pairs = play(rng, effects, 3125)
            result, kept, forecast, _ = evaluate(sums(digest), pairs)
            # The re-checks are on today: what counts is the change against today.
            today = list(RECHECK)
            stay = [n for n in RECHECK if result[n][0] >= 0]
            base = value(today, own, mix)
            g = value(kept + stay, own, mix) - base
            gain.append(g)
            cast.append(forecast)
            kept_n.append(len(kept))
            bad_n.append(sum(own[k] < 0 for k in kept))
            off += [result[n][0] - effects[n] for n in result]
            said.append(result["OnNothing"][1])
            final.append(g if rng.gauss(g, 171 / math.sqrt(4000)) >= 0 else 0.0)
            blind.append(value([r for r, _ in RULES] + today, own, mix) - base)
            each = 171 / math.sqrt(50000 / len(RULES))
            single.append(value([r for r, _ in RULES if rng.gauss(own[r] + sum(mix.get((r, t), 0) for t in today), each) > BAR] + today, own, mix) - base)
        print(f"   {m:+.1f}, {s:.1f}, {mixing:.1f}          {mean(said):.2f}, {sd(off):.2f}       {mean(kept_n):4.1f}   {mean(bad_n):4.1f}        {mean(gain):+4.1f} ± {sd(gain):.1f}"
              f"     {100 * mean([g < 0 for g in gain]):3.0f}%      {mean(cast):+4.1f}        {mean(final):+4.1f}            {mean(blind):+5.1f}     {mean(single):+4.1f}")
    print("   *  4,000 games at 60+0.6, merged at 0 or better.  ** the same 50,000 games as 14 matches of 3,571, same bar.")
    print("\nC. How often a rule is kept (bar +0.5, no groups), by its true worth, 50,000 games:")
    e = 0.77
    print("   " + "   ".join(f"{t:+.1f}: {50 * math.erfc((BAR - t) / e / math.sqrt(2)):.0f}%" for t in (-2, -1, 0, 0.5, 1, 1.5, 2, 3)))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="what", required=True)
    p = sub.add_parser("inputs"); p.add_argument("--engine", required=True); p.add_argument("--check", action="store_true")
    p = sub.add_parser("form"); p.add_argument("--engine", required=True); p.add_argument("--check", action="store_true")
    p.add_argument("--commit", required=True); p.add_argument("--bench", required=True)
    p = sub.add_parser("read"); p.add_argument("id", nargs="?"); p.add_argument("--save"); p.add_argument("--file")
    p = sub.add_parser("simulate"); p.add_argument("--reps", type=int, default=200)
    a = parser.parse_args()
    if a.what == "inputs":
        print("\n".join(inputs(a.engine, a.check)))
    elif a.what == "form":
        print(json.dumps(form(a.engine, a.commit, a.bench, a.check), indent=1))
    elif a.what == "simulate":
        simulate(a.reps)
    else:
        if not (a.id or a.file):
            sys.exit("give a tune's number or --file")
        data = json.load(open(a.file)) if a.file else fetch(a.id)
        if a.save:
            json.dump(data, open(a.save, "w"), indent=1)
        report(data)

if __name__ == "__main__":
    main()
