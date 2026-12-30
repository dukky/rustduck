"""merge.py: joins sampler output, judges and net values into screen.rs's input.
merge.py ids PLAY.. > sample.txt (id;fen, games shuffled)
merge.py roots PLAY.. > roots.txt (id;fen of searched game positions)
merge.py scale GAMES roots.txt PLAY.. -- plenty* -- obsidian* : each judge's scale (cp to expected points), fitted to the
  results of the development games on the game positions themselves. No other rows and no set-aside game are used.
merge.py all sample.txt PLAY.. -- plenty* -- obsidian* -- new old -- S1 S2 > data
The sampler's field 5 is the node's alpha bound (side to move's view), NOT the root score. The pilot of 29 Dec took positions
near alpha for its scale; `scale` with a sample file instead of roots.txt repeats that for comparison."""
import sys, math, random, glob
def rows(files):
    res, r = {}, []
    for f in files:
        for l in open(f):
            w = l.rstrip("\n").split(";")
            if w[0] == "P": continue
            if w[0] == "R": res[w[1]] = int(w[2])
            else: r.append(w)
    return r, res
def judge(files): return {w[0]: w for f in files for w in (l.rstrip("\n").split(";") for l in open(f)) if len(w) == 4}
def split(a):
    parts = [[]]
    for x in a: parts.append([]) if x == "--" else parts[-1].append(x)
    return parts
mode, a = sys.argv[1], sys.argv[2:]
if mode == "roots":
    i = 0
    for f in a:
        for l in open(f):
            w = l.rstrip("\n").split(";")
            if w[0] == "P": print(f"{i};{w[4]};{w[1]}"); i += 1
    sys.exit()
if mode == "scale":
    parts = split(a)
    fin = {w[0]: w[2].strip() == "1" for w in (l.split(";") for l in open(parts[0][0]))}
    r, res = rows(parts[0][2:])
    roots = [l.rstrip("\n").split(";") for l in open(parts[0][1])]
    for j in map(judge, parts[1:]):
        for lo, hi in ((0, 1500),):
            d = []
            for w in roots:
                x = j.get(w[0]); s = r[int(w[0])] if len(w) == 2 else None
                g = w[2] if s is None else s[0]
                if not x or fin[g] or g not in res or abs(int(x[1])) >= hi or s and abs(int(x[1]) - int(s[5])) >= 40: continue
                d.append((int(x[1]), 0.5 + 0.5 * res[g] * (1 if w[1].split()[1] == "w" else -1)))
            e = {s: sum((1 / (1 + math.exp(-c / s)) - t) ** 2 for c, t in d) / len(d) for s in range(50, 500, 5)}
            s = min(e, key=e.get); ok = [k for k in e if e[k] < e[s] * 1.002]
            print(f"scale {s} (within 0.2% of the best error: {min(ok)}-{max(ok)}) on {len(d)} positions, mse {e[s]:.4f}")
    sys.exit()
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
    parts = split(a)
    r, res = rows(parts[0][1:])
    ids = [l.split(";")[0] for l in open(parts[0][0])]
    J = [judge(parts[1]), judge(parts[2])]
    V = [dict(zip(ids, (l.strip().split(";") for l in open(f)))) for f in parts[3]]
    S = [float(x) for x in parts[4]]
    n = 0
    for i in ids:
        w = r[int(i)]; x = [j.get(i) for j in J]
        if not all(x) or x[0][2] in ("(none)", "0000") or len(x[0][2]) < 4: continue
        t = [1 / (1 + math.exp(-max(-9999, min(9999, int(q[1]))) / s)) for q, s in zip(x, S)]
        v = [V[0][i], V[1][i]]
        print(";".join([w[0], w[2], w[3], w[5], w[8], w[9], f"{t[0]:.5f}", f"{t[1]:.5f}", x[0][2], x[1][2], *v[0], *v[1], w[1]])); n += 1
    print(n, "positions", file=sys.stderr)
