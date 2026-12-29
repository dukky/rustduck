"""measure.py: errors of values at tree nodes by use, distance from the bound and kind; the candidate measures on pairs of our nets with known Elo."""
import glob, os, collections, numpy as np, chess
P = [l.rstrip('\n').split(';') for l in open('pos.txt')]
def truth(stem, n):
    t = np.full((n, 2), np.nan)
    for f in glob.glob(stem + '.?'):
        for l in open(f):
            w = l.split()
            if len(w) == 3: t[int(w[0])] = [float(w[1]), float(w[2])]
    return t
NF = [l.strip() for l in open('nodefens.txt')]; QF = [l.strip() for l in open('qfens.txt')]; T, QT = truth('truth', len(NF)), truth('qtruth', len(QF)); ix = {f: i for i, f in enumerate(NF)}
KJ = np.array([1 / 82, 1 / 88])                  # the judges' scales, from game results (moves.py)
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40)))
t = sg(T * KJ).mean(1); qt = sg(QT * KJ).mean(1); okq = np.isfinite(qt)
def scale(v, y):
    lo, hi = 1e-3, 5e-2; g = .618; f = lambda k: ((sg(v * k) - y) ** 2).mean()
    for _ in range(40):
        a, b = hi - g * (hi - lo), lo + g * (hi - lo)
        if f(a) < f(b): hi = b
        else: lo = a
    return (lo + hi) / 2
R = []; key = collections.OrderedDict()
for tr in (0, 1):
    for f in glob.glob(('nodes-old-?.txt', 'nodes-new-?.txt')[tr]):
        for l in open(f):
            w = l.split(None, 13); fen = w[13].strip(); i = ix[fen]
            if not np.isfinite(t[i]) or abs(int(w[6])) > 1500: continue
            R.append((tr, {'Q': 0, 'N': 1, 'P': 2}[w[2]], int(w[3]), int(w[4]), *map(int, w[5:13]), i, int(w[0])))
R = np.array(R); tree, kind, dep, ply, al, be = R[:, :6].T; raw = R[:, 6:8]; ce = R[:, 8:10]; se = R[:, 10:12]; fi = R[:, 12]; pos = R[:, 13]
u, inv = np.unique([P[p][4] for p in pos], return_inverse=True)
y = t[fi]; k = [scale(raw[:, n].astype(float), y) for n in (0, 1)]; kq = k
print(len(R), 'nodes,', len(NF), 'positions; scale old, new', [round(1 / x) for x in k])
kt = np.array(k)[tree]; B = sg(be * kt)
V = lambda a, n: sg(a[:, n] * k[n])
def ci(d, w=None):          # mean and 95% by opening
    m = d.mean(); s = np.bincount(inv if w is None else inv[w], d - m, len(u)); return m, 1.96 * np.sqrt((s ** 2).sum()) / len(d)
err = lambda v: 1e4 * (v - y) ** 2
def wrong(v): return 1e2 * np.abs(y - B) * ((v >= B) != (y >= B))
def line(name, w):
    if w.sum() < 100: return
    o = []
    for f in (err, wrong):
        a, b = f(V(raw, 0))[w], f(V(raw, 1))[w]; m, c = ci(a - b, w); o.append(f'{a.mean():7.2f} {b.mean():7.2f}  less {100 * m / a.mean():5.1f} +-{100 * c / a.mean():4.1f}%')
    print(f'{name:44s} {w.sum():6d}   ' + '   |  '.join(o))
print('nodes: squared error x1e4 (old, new) | cost of the wrong side of beta, hundredths of a point (old, new); raw values')
all_ = np.ones(len(R), bool); line('all', all_); line('tree of old', tree == 0); line('tree of new', tree == 1); line('quiescence', kind == 0); line('full-width, null window', kind == 1); line('  depth 1-2', (kind == 1) & (dep <= 2)); line('  depth 3-7', (kind == 1) & (dep > 2) & (dep < 8)); line('  depth 8+', (kind == 1) & (dep > 7))
D = np.abs(V(raw, 0) - B) * 100
for a, b in ((0, 5), (5, 10), (10, 20), (20, 40), (40, 101)): line(f'old value {a}-{b} hundredths from beta', (D >= a) & (D < b))
DT = np.abs(y - B) * 100
for a, b in ((0, 5), (5, 10), (10, 20), (20, 40), (40, 101)): line(f'truth {a}-{b} hundredths from beta', (DT >= a) & (DT < b))
print('with correction and hash bound (as the uses see it):')
raw_ = raw; raw = se; line('all', all_); line('quiescence', kind == 0); line('full-width, null window', kind == 1); raw = ce; print('with correction only:'); line('all', all_); line('quiescence', kind == 0); raw = raw_
# Decisions
mg = {1: 60, 2: 120, 3: 180, 4: 270, 5: 360, 6: 450, 7: 540}
print('decisions at the present margins: fires % (old, new); wrong % of those; cost per 100 nodes seen (old, new), by the value the use sees')
def dec(name, w, fire, bad):
    o = []
    for n in (0, 1): f = w & fire(n); o.append((100 * f.sum() / w.sum(), 100 * np.mean(bad[f]), 100 * 100 * np.sum(np.abs(y - B)[f & bad]) / w.sum()))
    d = 1e4 * np.abs(y - B) * bad * (fire(0).astype(float) - fire(1).astype(float)); m, c = ci(d[w], w)
    print(f'{name:36s} {w.sum():6d}  fires {o[0][0]:5.1f} {o[1][0]:5.1f}  wrong {o[0][1]:5.1f} {o[1][1]:5.1f}  cost {o[0][2]:6.1f} {o[1][2]:6.1f}  less {m:+.1f} +-{c:.1f}')
hi, lo = y < B, y >= B
s = lambda n: se[:, n] * (k[n] / kt)   # in the units of the tree's beta
q = kind == 0; N = kind == 1; M = np.array([mg.get(d, 0) for d in dep])
dec('stand pat at or over beta', q, lambda n: s(n) >= be, hi); dec('stand pat under beta though won', q, lambda n: s(n) < be, lo)
dec('reverse futility (depth 1-7)', N & (dep < 8), lambda n: s(n) - M >= be, hi); dec('null move entry (depth 3+)', N & (dep > 2), lambda n: s(n) >= be + 7, hi)
dec('futility: 75 + 50 a depth under (1-6)', N & (dep < 7), lambda n: s(n) + 75 + 50 * dep < be, lo)
# Kinds
val = {1: 1, 2: 3, 3: 3, 4: 5, 5: 9, 6: 99}; F = collections.defaultdict(lambda: np.zeros(len(NF), bool))
for i, f in enumerate(NF):
    b = chess.Board(f); us = b.turn; h = [0, 0]; und = pin = 0
    for sq, p in b.piece_map().items():
        if p.piece_type == 6: continue
        at = b.attackers(not p.color, sq)
        if at and p.piece_type > 1:
            d = bool(b.attackers(p.color, sq))
            if not d or min(val[b.piece_type_at(x)] for x in at) < val[p.piece_type]: h[p.color == us] += 1
        if b.is_pinned(p.color, sq): pin += 1
    r = max(len({x for z in b.attacks(b.king(c)) for x in b.attackers(not c, z) if b.piece_type_at(x) not in (1, 6)}) for c in (True, False))
    ph = sum(val[p.piece_type] for p in b.piece_map().values() if 1 < p.piece_type < 6)
    F['no piece hangs'][i] = h == [0, 0]; F['ours hangs, we move'][i] = h[1] > 0 and h[0] == 0; F['theirs hangs, we move'][i] = h[0] > 0 and h[1] == 0; F['both'][i] = h[0] > 0 and h[1] > 0
    F['a pin'][i] = pin > 0; F['king ring attacked by 0-1'][i] = r < 2; F['king ring by 2'][i] = r == 2; F['king ring by 3+'][i] = r > 2; F['pieces 40+'][i] = ph >= 40; F['pieces 20-39'][i] = 20 <= ph < 40; F['pieces under 20'][i] = ph < 20
print('kinds of node:')
for n, v in F.items(): line(n, v[fi])
# Candidate measures on pairs of nets
val_ = {'old': raw[:, 0].astype(float), 'new': raw[:, 1].astype(float)}; qv = {}
for f in glob.glob('nets-out/*.nodefens'):
    n = os.path.basename(f)[:-9]; a = np.loadtxt(f); b = np.loadtxt(f'nets-out/{n}.qfens')
    if len(a) == len(NF) and len(b) == len(QF): val_[n] = a[fi]; qv[n] = b
for n in ('old', 'new'):
    if os.path.exists(f'nets-out/{n}.qfens'): qv[n] = np.loadtxt(f'nets-out/{n}.qfens')
qg = np.arange(len(QF))[okq]
def ms(n):
    v = val_[n]; kk = scale(v, y); a = sg(v * kk); o = {'M1': (a - y) ** 2, 'M2': np.abs(y - B) * ((a >= B) != (y >= B))}; o['M3'] = np.where(q, o['M2'], np.nan)
    if n in qv: b = qv[n][okq]; o['M0'] = (sg(b * scale(b, qt[okq])) - qt[okq]) ** 2
    return o
PA = [('new', 'old', 56.2, 6.1), ('experts', 'ctl-s1', 33.4, 6.1), ('h1024', 'h1536', -43.8, 6.1), ('rel512', 'a-s1', 79.9, 6.2), ('wide', 'a-s1', 23.8, 6.1), ('kb64a', 'expcont', 6.1, 3.7)]
S = {n: ms(n) for n in val_}; rng = np.random.default_rng(1); G = {}
W = rng.multinomial(len(u), np.ones(len(u)) / len(u), 300)[:, inv]; WQ = rng.poisson(1, (300, okq.sum()))
print('net           ' + '  '.join(f'{m}' for m in ('M0', 'M1', 'M2', 'M3')))
for n in S: print(f'{n:10s}', *['%.3f' % (1e3 * np.nanmean(S[n][m])) if m in S[n] else '-' for m in ('M0', 'M1', 'M2', 'M3')])
print('pair: Elo; less error in % (95%)')
for a, b, e, ee in PA:
    if a not in S or b not in S: continue
    o = []
    for m in ('M0', 'M1', 'M2', 'M3'):
        if m not in S[a] or m not in S[b]: o.append('-'); continue
        x, z = S[a][m], S[b][m]; g = 100 * (1 - np.nanmean(x) / np.nanmean(z)); w = WQ if m == 'M0' else W; x0, z0 = np.nan_to_num(x), np.nan_to_num(z)
        bs = 100 * (1 - (w @ x0) / (w @ z0)); G.setdefault(m, []).append((g, bs.std(), e, ee)); o.append(f'{g:+6.2f} +-{1.96 * bs.std():4.2f}')
    print(f'{a:8s} v {b:8s} {e:+6.1f}   ' + '   '.join(o))
for m in sorted(G):
    g, sd, e, ee = np.array(G[m]).T; c = (g * e).sum() / (g * g).sum(); r = e - c * g
    lo_ = [e[i] - g[i] * (np.delete(g, i) * np.delete(e, i)).sum() / (np.delete(g, i) ** 2).sum() for i in range(len(g))]
    print(f'{m}: Elo a percent {c:.1f}, scatter {np.sqrt((r ** 2).mean()):.1f} Elo, left out one at a time {np.sqrt(np.mean(np.square(lo_))):.1f}; residuals', *['%+.0f' % x for x in lo_])
