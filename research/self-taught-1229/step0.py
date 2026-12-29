"""step0.py DIR: step 0 of the plan. Reads st-meta.txt (judged places) and o/r? (places FILE 500, then places FILE 5000,20000 for the first 5,000).
What quiescence repairs; the forecast from the position alone on the damage left; labels against the judges; writes the frozen weights to weights.json."""
import sys, json, numpy as np, chess
M = [l.split(' ', 9) for l in open(sys.argv[1] + '/data/st-meta.txt')]; n = len(M); O = [None] * n; L = {}
for p in range(4):
    r = [l.split()[1:] for l in open(f'{sys.argv[1]}/o/r{p}') if l.startswith('L ')]; ids = [i for i in range(n) if (i + 1) % 4 == p]; i2 = [i for i in ids if i < 5000]
    assert len(r) == len(ids) + len(i2)
    for i, x in zip(ids, r): O[i] = list(map(float, x))
    for i, x in zip(i2, r[len(ids):]): L[i] = list(map(float, x[9:]))
O = np.array(O); K = 1 / 173; sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -5000, 5000))); sc = lambda x: sg(np.clip(x, -3000, 3000) * K)
q = np.array([m[0] == 'Q' for m in M]); N = np.array([m[0] == 'N' for m in M]); dep, be, ro, rn, s = np.array([[float(x) for x in m[1:6]] for m in M]).T
T = np.array([[float(x) for x in m[6:8]] for m in M]); Y = np.c_[sg(T[:, 0] / 82), sg(T[:, 1] / 88)]; op = np.unique([m[8] for m in M], return_inverse=True)[1]
F, qv, a500 = O[:, 2:8], O[:, 8], O[:, 9]; print(n, 'places; own raw value equals the stored one:', round(np.mean(O[:, 0] == rn), 4), ' no 500-node answer:', int(np.isnan(a500).sum()))
v, B = sg(s * K), sg(be * K); mg = np.array([{1: 60, 2: 120, 3: 180, 4: 270, 5: 360, 6: 450, 7: 540}.get(x, 0) for x in dep])
bad = 0
val = {2: 3, 3: 3, 4: 5, 5: 9, 1: 1, 6: 99}
for i in range(0, n, 5):    # the engine's features against python-chess
    b = chess.Board(M[i][9]); us = b.turn; h = [0, 0]; g = [0, 0]; pin = 0
    for sq, p in b.piece_map().items():
        if p.piece_type == 6: continue
        at = b.attackers(not p.color, sq)
        if at and p.piece_type > 1 and (not b.attackers(p.color, sq) or min(val[b.piece_type_at(x)] for x in at) < val[p.piece_type]): h[p.color == us] += 1; g[p.color == us] = max(g[p.color == us], val[p.piece_type])
        pin += b.is_pinned(p.color, sq)
    bad += [*h, *g, pin, sum(val[p.piece_type] for p in b.piece_map().values() if 1 < p.piece_type < 6)] != list(F[i])
print('features differing from python-chess:', bad)
def left(t):   # damage left once quiescence has looked at captures: wrong cuts, wrongly left out moves, quiescence still below a limit the truth reaches (or above one it does not)
    c = 100 * np.abs(t - B); cuts = q & (s >= be)
    act = c * ((cuts & (t < B)) | (N & (dep < 8) & (s - mg >= be) & (t < B)) | (N & (dep < 7) & (s + 75 + 50 * dep < be) & (t >= B))); m = q & (s < be)
    return act, c * (m & (qv < be) & (t >= B)), c * (m & (qv >= be) & (t < B)), c * (m & (t >= B)), c * ((v >= B) != (t >= B))
t = Y.mean(1); act, miss, over, m0, whole = left(t); D = act + miss + over
print(f'stand pat below beta though won, cost >= 5: {100 * (m0 >= 5).mean():.1f}% of places, after quiescence {100 * (miss >= 5).mean():.1f}%; damage repaired {100 * (1 - miss.sum() / m0.sum()):.0f}%; new wrong cuts by quiescence {100 * over.sum() / m0.sum():.0f}% of it')
print(f'damage left / whole damage {100 * D.sum() / whole.sum():.0f}%: acts {100 * act.sum() / D.sum():.0f}%, quiescence still too low {100 * miss.sum() / D.sum():.0f}%, wrongly too high {100 * over.sum() / D.sum():.0f}%; places with >= 5 left {100 * (D >= 5).mean():.1f}%')
rng = np.random.default_rng(1); U = op.max() + 1; Wt = rng.multinomial(U, np.ones(U) / U, 1000)[:, op]
def X(v, J=None):
    h = [(F[:, 0] > 0) * 1., (F[:, 1] > 0) * 1.]; u = v * (1 - v); C = [np.ones(n), *F.T, h[0], h[1], h[0] * h[1], v, u, u * F[:, 5], u * h[0]]
    return np.array(C + ([J, J * u] if J is not None else [])).T
def fit(X, y): return np.linalg.lstsq(X.T @ X + 1e-3 * np.eye(X.shape[1]), X.T @ y, rcond=None)[0]
def top(p, x=20): a = np.zeros(n, bool); a[np.argsort(-p, kind='stable')[:int(n * x / 100)]] = 1; return a
raw = sc(rn); J = np.abs(raw - sg(ro / 190)); base = None
print('share held by the picked fifth, forecast made on half the openings and tested on the other, 20 splits (mean): damage left [95%] | whole | act only')
for name, Z in (('position, own raw value, old net', X(raw, J)), ('position, own raw value', X(raw)), ('position, searched value (not position alone)', X(v)), ('a random fifth', None)):
    A = []
    for k in range(20):
        h = np.random.default_rng(k).random(U)[op] < .5; p = np.random.default_rng(99 + k).random(n)
        if Z is not None:
            w = [fit(Z[a], D[a]) for a in (h, ~h)]; p = np.where(h, Z @ w[1], Z @ w[0])
        w = np.zeros(n, bool)
        for a in (h, ~h): w |= a & (p >= np.quantile(p[a], .8))
        A.append([100 * D[w].sum() / D.sum(), 100 * whole[w].sum() / whole.sum(), 100 * act[w].sum() / act.sum()])
        if k == 0: bs = 100 * (Wt @ (D * w)) / (Wt @ D); w0 = w
    A = np.mean(A, 0); print(f'  {name:46s} {A[0]:4.0f}% [{np.percentile(bs, 2.5) - bs.mean() + A[0]:.0f}, {np.percentile(bs, 97.5) - bs.mean() + A[0]:.0f}] | {A[1]:3.0f}% | {A[2]:3.0f}%')
    if name == 'position, own raw value': pk = w0
w = fit(X(raw), D); p = X(raw) @ w; th = np.quantile(p, .8)
json.dump({'weights': list(map(float, w)), 'threshold': float(th)}, open(sys.argv[1] + '/weights.json', 'w')); print('frozen weights', ' '.join(f'{x:.6g}' for x in w), ' threshold', round(float(th), 4))
print('labels against the judges, squared error x1000, first 5,000 places')
I = np.array(sorted(L)); I = I[~np.isnan(np.array([L[i] for i in I])).any(1)]; Q = np.array([L[i] for i in I]); PK = pk[I]
for nm, z in (('all', np.ones(len(I), bool)), ('picked', PK), ('others', ~PK)):
    e = lambda x: 1000 * ((x[I[z]] if len(x) == n else x[z]) - t[I[z]]) ** 2
    E = [e(raw), e(v), e(sc(np.nan_to_num(a500, nan=0) + np.where(np.isnan(a500), s, 0))), e(sc(Q[:, 0])), e(sc(Q[:, 1]))]; b = np.random.default_rng(3).multinomial(z.sum(), np.ones(z.sum()) / z.sum(), 500); r = 100 * (1 - (b @ E[3]) / (b @ E[0]))
    print(f'  {nm:7s} {z.sum():5d}: net {E[0].mean():.1f}, value used {E[1].mean():.1f}, 500 nodes {E[2].mean():.1f}, 5,000 {E[3].mean():.1f}, 20,000 {E[4].mean():.1f}; 5,000 against the net -{r.mean():.0f}% [{np.percentile(r, 2.5):.0f}, {np.percentile(r, 97.5):.0f}]')
g = np.isfinite(a500); tgt = np.where(g, sc(np.nan_to_num(a500)), v)
print('value moved a fifth of the way to our own 500-node answer, judged by the outside engines: fall of whole damage | of the damage at places that act')
for nm, z in (('all places', np.ones(n, bool)), ('picked fifth', pk), ('random fifth', np.random.default_rng(5).random(n) < .2)):
    a = np.clip(v + .2 * (tgt - v) * z, 1e-6, 1 - 1e-6); s2 = np.log(a / (1 - a)) / K; c = 100 * np.abs(t - B)
    ac = lambda S: (c * ((q & (S >= be) & (t < B)) | (N & (dep < 8) & (S - mg >= be) & (t < B)) | (N & (dep < 7) & (S + 75 + 50 * dep < be) & (t >= B)))).sum()
    print(f'  {nm:14s} {100 * (1 - (c * ((s2 >= be) != (t >= B))).sum() / (c * ((s >= be) != (t >= B))).sum()):5.1f}% | {100 * (1 - ac(s2) / ac(s)):5.1f}%')
