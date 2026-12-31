# elo.py : every arm in games/, Elo by opening pair with 95% interval
import glob, re, math, collections
arms = collections.defaultdict(list)
for f in sorted(glob.glob("games/*.pgn")):
    a = re.sub(r"-\d+\.pgn$", "", f.split("/")[1]); w = None; p = {}
    for l in open(f):
        if l.startswith("[Round"): rd = l.split('"')[1]
        if l.startswith("[White "): w = l.split('"')[1]
        if l.startswith("[Result"):
            r = {"1-0": 1, "0-1": 0, "1/2-1/2": .5}.get(l.split('"')[1])
            if r is not None: p.setdefault(rd.split('.')[0], []).append(r if w == "arm" else 1 - r)
    arms[a] += [sum(v) / 2 for v in p.values() if len(v) == 2]
e = lambda s: -400 * math.log10(1 / min(max(s, 1e-3), 1 - 1e-3) - 1)
for a, v in sorted(arms.items()):
    n = len(v)
    if n < 5: continue
    m = sum(v) / n; s = 1.96 * math.sqrt(sum((x - m) ** 2 for x in v) / (n - 1) / n)
    print("%-34s %6d games  %+6.1f [%+.1f, %+.1f]" % (a, 2 * n, e(m), e(m - s), e(m + s)))
