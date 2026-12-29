"""merge.py: joins sampler output, judges and net values into screen.rs's input; fits each judge's scale to game results.
merge.py ids PLAY.. > sample.txt (id;fen, games shuffled) ; merge.py all sample.txt PLAY.. -- plenty* -- obsidian* -- new old > data"""
import sys, math, random, glob
def rows(files):
    res, r = {}, []
    for f in files:
        for l in open(f):
            w = l.rstrip("\n").split(";")
            if w[0] == "R": res[w[1]] = int(w[2])
            else: r.append(w)
    return r, res
mode, a = sys.argv[1], sys.argv[2:]
if mode == "ids":
    r, res = rows(a)
    g = {}
    for i, w in enumerate(r): g.setdefault(w[0], []).append((i, w))
    k = sorted(g); random.Random(1).shuffle(k)
    # A judge must have something to choose; the last game of a file may be cut.
    for x in k:
        if x in res:
            for i, w in g[x]: print(f"{i};{w[9]}")
else:
    parts = [[]]
    for x in a: parts.append([]) if x == "--" else parts[-1].append(x)
    r, res = rows(parts[0][1:])
    ids = [l.split(";")[0] for l in open(parts[0][0])]
    def judge(files): return {w[0]: w for f in files for w in (l.rstrip("\n").split(";") for l in open(f)) if len(w) == 4}
    J = [judge(parts[1]), judge(parts[2])]
    V = [dict(zip(ids, (l.strip().split(";") for l in open(f)))) for f in parts[3]]
    S = []
    for j in J:
        # Positions whose score is near the root's stand for the game: its result fits the scale.
        d = []
        for i, w in enumerate(r):
            x = j.get(str(i))
            if x and abs(int(x[1])) < 1500 and abs(int(x[1]) - int(w[5])) < 40:
                d.append((int(x[1]), 0.5 + 0.5 * res[w[0]] * (1 if w[9].split()[1] == "w" else -1)))
        best = min((sum((1 / (1 + math.exp(-c / s)) - t) ** 2 for c, t in d) / len(d), s) for s in range(50, 400, 5))
        S.append(best[1]); print(f"scale {best[1]} on {len(d)} positions, mse {best[0]:.4f}", file=sys.stderr)
    n = 0
    for i in ids:
        w = r[int(i)]; x = [j.get(i) for j in J]
        if not all(x) or x[0][2] in ("(none)", "0000") or len(x[0][2]) < 4: continue
        t = [1 / (1 + math.exp(-max(-9999, min(9999, int(q[1]))) / s)) for q, s in zip(x, S)]
        v = [V[0][i], V[1][i]]
        print(";".join([w[0], w[2], w[3], w[5], w[8], w[9], f"{t[0]:.5f}", f"{t[1]:.5f}", x[0][2], x[1][2], *v[0], *v[1]])); n += 1
    print(n, "positions", file=sys.stderr)
