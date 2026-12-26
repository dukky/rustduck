#!/usr/bin/env python3
"""The bookkeeping of a tune of the net's last layer on game results (docs/last-layer-tune.md).

Games are played by `rustduck lastgames` (servers) or by the program on the card; both write the same
log lines. This script says what to play and turns the logs into the next centre.

  last_layer_tune.py layer  STATE OUT.layer              the centre of the next round (its `base=`)
  last_layer_tune.py round  STATE LOG...                 take in the finished round's logs, move the centre
  last_layer_tune.py show   STATE                        the estimates and how sure they are
  last_layer_tune.py damage DIRS IN.layer OUT.layer SIZE SEED USE    move every direction by SIZE, signs at random
  last_layer_tune.py add    STATE FROM TO [c=STEP] [at=start] LOG...   take in pairs FROM to TO-1, played at the present centre, or at=start around the base, by the
                                                         tune's step or by c; tells what they say alone and how far they agree with those before
  last_layer_tune.py move   STATE OUT.layer              centre from everything taken in so far
  last_layer_tune.py elo    FROM TO LOG...               a match from the logs of all its machines
  last_layer_tune.py start  STATE key=value...           dirs= base= use= c= h= prior= pairs= seed= [estimator=above|part|result]

estimator: what a direction of bucket b is credited with. above: the gain in bucket b and in the bucket before it, since a search looks ahead into b
(known-answer logs of 26 December: 20 of 29 Elo seen); part: bucket b alone (11 of 29); result: the game's result (all of it, but far more noise).
h: Elo a direction and squared unit that the estimator sees: one number, or eight, by bucket, divided by commas.
prior: how far from the best a value is expected to be (one standard deviation, in units); it holds back
what the games do not show. All rounds have the same number of pairs, dealt once: round r plays pairs
r x pairs to (r + 1) x pairs - 1. A round is taken in only when every pair of it is there.
"""
import json
import math
import sys

BUCKETS, N = 8, 33
SCORE_PER_ELO = math.log(10) / 1600  # expected score a point of Elo, near 1/2


def read_layer(path):
    with open(path) as f:
        words = [float(x) for x in f.read().split()]
    if len(words) != BUCKETS * N:
        sys.exit(f"{path}: {len(words)} numbers, not {BUCKETS * N}")
    return words


def write_layer(path, words):
    with open(path, "w") as f:
        for b in range(BUCKETS):
            f.write(" ".join(str(max(-32768, min(32767, math.floor(w + 0.5)))) for w in words[b * N:(b + 1) * N]) + "\n")


def read_dirs(path, use):
    dirs = []
    with open(path) as f:
        for line in f:
            x = line.split()
            if len(x) == N + 2 and int(x[1]) < use:
                dirs.append((int(x[0]), [float(v) for v in x[2:]]))
    if len(dirs) != BUCKETS * use:
        sys.exit(f"{path}: {len(dirs)} directions, not {BUCKETS * use}")
    return dirs


def moved(words, dirs, t):
    out = list(words)
    for (b, d), x in zip(dirs, t):
        for i, v in enumerate(d):
            out[b * N + i] += 8192 * x * v
    return out


def mix64(x):
    m = (1 << 64) - 1
    x = (x + 0x9E3779B97F4A7C15) & m
    x = ((x ^ (x >> 30)) * 0xBF58476D1CE4E5B9) & m
    x = ((x ^ (x >> 27)) * 0x94D049BB133111EB) & m
    return x ^ (x >> 31)


def signs(seed, pair, n):
    m = (1 << 64) - 1
    r = mix64((seed * 0x9E3779B97F4A7C15 + pair + 1) & m)
    return [1 if mix64((r + j) & m) >> 40 & 1 else -1 for j in range(n)]


def read_pairs(paths, first, last):
    pairs = {}
    for path in paths:
        with open(path) as f:
            for line in f:
                x = line.split()
                if len(x) != 13 or x[0] != "P" or x[-1] != ".":
                    continue
                k = int(x[1])
                if first <= k < last and k not in pairs:
                    pairs[k] = ((float(x[2]) + float(x[3])) / 2 - 0.5, [float(v) for v in x[4:12]])
    return pairs


def slopes(pairs, buckets, seed, estimator):
    """For each direction the mean of sign x gain and its variance."""
    n, out = len(pairs), []
    total, square = [0.0] * len(buckets), [0.0] * len(buckets)
    for k, (score, part) in pairs.items():
        for j, s in enumerate(signs(seed, k, len(buckets))):
            b = buckets[j]
            y = score if estimator == "result" else part[b] + (part[b + 1] if estimator == "above" and b + 1 < BUCKETS else 0.0)
            total[j] += s * y
            square[j] += y * y
    for a, q in zip(total, square):
        out.append((a / n, max(q / n - (a / n) ** 2, 1e-9) / n))
    return out


def estimate(rounds, c, h, prior):
    """Where the best is, from every round's centre and slopes: Elo is taken to fall off as h x squared
    distance in every direction, so a slope at a centre points at a place; the places are averaged by
    their precision, with the start as one more witness. rounds: [(centre, [(slope, variance)][, step if not c])]."""
    t, z = [], []
    n = len(rounds[0][0])
    for j in range(n):
        unit = 4 * (h[j * BUCKETS // n] if isinstance(h, list) else h) * SCORE_PER_ELO
        top, weight, raw, raw_var = 0.0, 1 / prior ** 2, 0.0, 0.0
        for centre, s, *step in rounds:
            k = unit * (step[0] if step else c)
            w = k * k / s[j][1]
            top += w * (centre[j] + s[j][0] / k)
            weight += w
            raw += k * s[j][0] / s[j][1]
            raw_var += k * k / s[j][1]
        t.append(top / weight)
        z.append(raw / math.sqrt(raw_var))
    return t, z


def load(path):
    with open(path) as f:
        return json.load(f)


def save(path, state):
    with open(path, "w") as f:
        json.dump(state, f, indent=1)


def show(state):
    dirs = read_dirs(state["dirs"], state["use"])
    print(f"{len(state['rounds'])} rounds of {state['pairs']} pairs, {len(dirs)} directions, step {state['c']}, h {state['h']}, prior {state['prior']}")
    for j, (b, _) in enumerate(dirs):
        z = f"{state['z'][j]:+6.2f}" if state["rounds"] else "     -"
        print(f"bucket {b} direction {j % state['use']}: {state['centre'][j]:+7.2f}  z of the slopes {z}")
    if state["rounds"]:
        q = sum(z * z for z in state["z"])
        print(f"sum of z squared {q:.1f}; {len(dirs)} +- {math.sqrt(2 * len(dirs)):.1f} is what chance gives (later rounds near the best add little)")


def main():
    a = sys.argv[1:]
    if a[:1] == ["start"] and len(a) > 2:
        o = dict(x.split("=", 1) for x in a[2:])
        state = {"dirs": o["dirs"], "base": o["base"], "use": int(o["use"]), "c": float(o["c"]), "h": [float(x) for x in o["h"].split(",")] if "," in o["h"] else float(o["h"]), "prior": float(o["prior"]),
                 "pairs": int(o["pairs"]), "seed": int(o["seed"]), "estimator": o.get("estimator", "part"), "rounds": []}
        state["centre"] = [0.0] * len(read_dirs(state["dirs"], state["use"]))
        save(a[1], state)
        show(state)
    elif a[:1] == ["layer"] and len(a) == 3:
        s = load(a[1])
        write_layer(a[2], moved(read_layer(s["base"]), read_dirs(s["dirs"], s["use"]), s["centre"]))
        r = len(s["rounds"])
        print(f"round {r}: from={r * s['pairs']} to={(r + 1) * s['pairs']} mode=tune base={a[2]} judgeby={s['base']} dirs={s['dirs']} use={s['use']} c={s['c']} seed={s['seed']}")
    elif a[:1] == ["round"] and len(a) > 2:
        s = load(a[1])
        dirs, r = read_dirs(s["dirs"], s["use"]), len(s["rounds"])
        pairs = read_pairs(a[2:], r * s["pairs"], (r + 1) * s["pairs"])
        if len(pairs) != s["pairs"]:
            sys.exit(f"round {r} has {len(pairs)} of {s['pairs']} pairs: not taken in")
        s["rounds"].append([s["centre"], slopes(pairs, [b for b, _ in dirs], s["seed"], s["estimator"])])
        s["centre"], s["z"] = estimate(s["rounds"], s["c"], s["h"], s["prior"])
        save(a[1], s)
        show(s)
    elif a[:1] == ["add"] and len(a) > 4:
        s, first, last = load(a[1]), int(a[2]), int(a[3])
        if any(first < y and x < last for x, y in s.setdefault("taken", [])):
            sys.exit("some of these pairs are in already")
        step, centre = s["c"], s["centre"]
        for x in [x for x in a[4:] if x.startswith(("c=", "at="))]:
            if x.startswith("c="):
                step = float(x[2:])
            elif x == "at=start":
                centre = [0.0] * len(centre)
            else:
                sys.exit(f"{x}?")
            a.remove(x)
        dirs, pairs = read_dirs(s["dirs"], s["use"]), read_pairs(a[4:], first, last)
        if len(pairs) != last - first:
            sys.exit(f"{len(pairs)} of {last - first} pairs: not taken in")
        new = slopes(pairs, [b for b, _ in dirs], s["seed"], s["estimator"])
        old = estimate(s["rounds"], s["c"], s["h"], s["prior"])[1] if s["rounds"] else None
        s["rounds"].append([centre, new, step])
        s["taken"].append([first, last])
        _, s["z"] = estimate(s["rounds"], s["c"], s["h"], s["prior"])
        save(a[1], s)
        print(f"pairs {first} to {last - 1} alone: sum of z squared {sum(x * x / v for x, v in new):.1f}, chance {len(new)} +- {math.sqrt(2 * len(new)):.0f}")
        if old:
            both = sum(z * x / math.sqrt(v) for z, (x, v) in zip(old, new))
            print(f"agreement with the pairs before (sum of products of z): {both:.1f}, chance 0 +- {math.sqrt(sum(z * z for z in old)):.1f}")
    elif a[:1] == ["move"] and len(a) == 3:
        s = load(a[1])
        s["centre"], s["z"] = estimate(s["rounds"], s["c"], s["h"], s["prior"])
        save(a[1], s)
        show(s)
        write_layer(a[2], moved(read_layer(s["base"]), read_dirs(s["dirs"], s["use"]), s["centre"]))
    elif a[:1] == ["elo"] and len(a) > 3:
        first, last = int(a[1]), int(a[2])
        v = [score + 0.5 for score, _ in read_pairs(a[3:], first, last).values()]
        if len(v) != last - first:
            sys.exit(f"{len(v)} of {last - first} pairs: no result yet")
        mean = sum(v) / len(v)
        e = 1.96 * math.sqrt(sum((x - mean) ** 2 for x in v) / len(v) / (len(v) - 1))
        elo = [-400 * math.log10(1 / x - 1) for x in (mean, mean - e, mean + e)]
        print("A against B: %+.2f [%+.2f, %+.2f], %d games" % (*elo, 2 * len(v)))
    elif a[:1] == ["show"] and len(a) == 2:
        show(load(a[1]))
    elif a[:1] == ["damage"] and len(a) == 7:
        dirs = read_dirs(a[1], int(a[6]))
        t = [float(a[4]) * s for s in signs(int(a[5]), 0, len(dirs))]
        write_layer(a[3], moved(read_layer(a[2]), dirs, t))
        print("moved by", *t)
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
