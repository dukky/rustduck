"""Signals per patch (candidate minus base) from the job's files: signals.py <labels dir> <m files dir> <out json>
Judge value of a move = Stockfish's expected score (W + D/2); moves outside its six get the sixth's value (or an extra label)."""
import json, sys, glob, gzip, math
import numpy as np
L = {}
for f in glob.glob(sys.argv[1] + '/**/label*.jsonl', recursive=True):
    for l in open(f):
        k, j, d = json.loads(l); L[k, j] = {m: (v[1][0] + v[1][1] / 2) / 1000 for m, v in d.items()}
X = {}
for f in glob.glob(sys.argv[1] + '/**/extra*.jsonl', recursive=True):
    for l in open(f):
        k, j, m, wdl = json.loads(l); X[k, j, m] = (wdl[0] + wdl[1] / 2) / 1000
missing = set(); Q = [json.loads(l)['k'] for l in open(sys.argv[4])] if len(sys.argv) > 4 else None
def reg(k, j, m):
    d = L[k, j]; b = max(d.values())
    if m in d: return b - d[m]
    missing.add((k, j, m)); v = X.get((k, j, m), min(d.values())); return max(0, b - min(v, b))
def at(it, i, lim):  # last completed iteration within a limit on column i (2 nodes, 3 ms)
    r = it[0]
    for x in it:
        if x[i] <= lim: r = x
    return r
sig = lambda s: 1 / (1 + math.exp(-max(-3000, min(3000, s)) / 200))
def one(p, k, j, tl):  # one engine's numbers on one position
    bm, ms, it = p; f = it[-1]; r = {}; J = max(L[k, j].values())
    r['regret'] = reg(k, j, bm); r['agree'] = float(L[k, j].get(bm, -1) == J)
    r['regret_time'] = reg(k, j, at(it, 3, tl)[4]); lo = at(it, 2, 25000); r['regret_25k'] = reg(k, j, lo[4])
    r['blunder'] = float(r['regret'] > .1)
    r['serr'] = (sig(f[1]), J); r['serr_time'] = (sig(at(it, 3, tl)[1]), J)
    r['depth'] = f[0] + math.log(max(1.0, 2e5 / max(1, f[2]))) / math.log(1.6); a = at(it, 3, tl); r['depth_time'] = a[0] + math.log(max(1.0, tl / max(1, a[3]))) / math.log(1.6)
    r['lognps'] = (ms, f[2])
    v = [x for x in it if x[2] >= 2000]; r['growth'] = (math.log(v[-1][2] / v[0][2]) / (v[-1][0] - v[0][0])) if len(v) > 2 and v[-1][0] > v[0][0] else np.nan
    r['settle'] = float(np.mean([abs(sig(x[1]) - sig(f[1])) for x in it[-5:-1]])) if len(it) > 4 else np.nan
    s = f[2]
    for x in reversed(it):
        if x[4] != bm: break
        s = x[2]
    r['stable'] = math.log(max(1, s)); return r
def patch(rows):
    S = {}
    for k, c, b in rows:
        if any(not p[2] for e in (c, b) for p in e) or any((k, j) not in L for j in range(3)): continue
        o = []
        for j in range(3):
            tl = .9 * min(c[j][2][-1][3], b[j][2][-1][3]); o.append((one(c[j], k, j, tl), one(b[j], k, j, tl), c[j][0] != b[j][0]))
        S[k] = o
    ks = sorted(S); D = {}
    for n in ('regret', 'regret_time', 'regret_25k', 'agree', 'blunder', 'depth', 'depth_time', 'growth', 'settle', 'stable'):
        D[n] = np.array([np.mean([x[0][n] - x[1][n] for x in S[k]]) for k in ks])
    for n in ('serr', 'serr_time'):  # each engine's score mapped to the judge's scale by its own fit, then absolute error
        e = []
        for z in (0, 1):
            a = np.array([x[z][n] for k in ks for x in S[k]]); g = np.log(a[:, 0] / (1 - a[:, 0])); M = np.c_[np.ones(len(g)), a[:, 0], np.tanh(g), g]
            w = np.linalg.lstsq(M, a[:, 1], rcond=None)[0]; e.append(np.abs(M @ w - a[:, 1]).reshape(-1, 3).mean(1))
        D[n] = e[0] - e[1]
    def hop(z): return np.array([np.mean([abs((S[k][j + 1][z]['serr'][0] - S[k][j][z]['serr'][0]) - (S[k][j + 1][z]['serr'][1] - S[k][j][z]['serr'][1])) for j in (0, 1)]) for k in ks])
    D['hop'] = hop(0) - hop(1)
    D['lognps'] = np.array([math.log(sum(x[0]['lognps'][1] for x in S[k]) / sum(x[0]['lognps'][0] for x in S[k])) - math.log(sum(x[1]['lognps'][1] for x in S[k]) / sum(x[1]['lognps'][0] for x in S[k])) for k in ks])
    D['regret_lost'] = np.array([D['regret'][n] if Q and Q[k] == 'lost' else np.nan for n, k in enumerate(ks)])
    D['changed'] = np.array([np.mean([x[2] for x in S[k]]) for k in ks]); return ks, D
R = {}
for f in sorted(glob.glob(sys.argv[2] + '/**/m-*.jsonl.gz', recursive=True)):
    for l in gzip.open(f, 'rt'):
        i, k, c, b = json.loads(l); R.setdefault(i, []).append((k, c, b))
out = {}
for i, rows in sorted(R.items()):
    ks, D = patch(rows); h = np.array(ks) % 2 == 0
    out[i] = dict(n=len(ks), ms=sum(p[1] for _, c, b in rows for e in (c, b) for p in e), s={n: [float(np.nanmean(v)), float(np.nanstd(v) / math.sqrt(np.sum(~np.isnan(v)))), float(np.nanmean(v[h])), float(np.nanmean(v[~h]))] for n, v in D.items()})
json.dump(out, open(sys.argv[3], 'w'))
json.dump(sorted(missing), open(sys.argv[3] + '.missing', 'w'))
print(len(out), 'patches; moves without a label:', len(missing))
