"""an3.py UNITS [SHARE]: test 3. A correction of the net's value from its inner numbers, taught by F's own deeper values; arms of equal nodes (a unit = 25,000), judged on test openings.
SHARE of the arm's units is its own kind, the rest ordinary, the same for all arms. Quiet boards only (not in check, F's best move takes nothing), in teaching and testing."""
import json, glob, sys, warnings, numpy as np, chess, collections
from sklearn.neural_network import MLPRegressor
from acts import acts
from eng import ej
warnings.filterwarnings('ignore')
U = int(sys.argv[1]); SH = float(sys.argv[2]) if len(sys.argv) > 2 else .5; sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40))); g = np.random.default_rng(4); KS = 142.
def quiet(F, u):
    b = chess.Board(F)
    if b.is_check() or u in ('(none)', '0000'): return False
    m = chess.Move.from_uci(u); return m in b.legal_moves and not b.is_capture(m) and not m.promotion
# ---- teaching rows: pool -> [(board, value for the side to move, group)]
P = collections.defaultdict(list); nm = 0
for f in sorted(glob.glob('gen.[0-9]')):
    for l in open(f):
        r = json.loads(l) if l.endswith('\n') else {'L': []}; nm += r.get('d', 0) >= .05
        for q in r['L']:
            if not quiet(q[1], q[3]): continue
            t = q[0] if q[0] != 'fam' else 'in' if q[6] >= .03 else 'out' if q[6] <= -.01 else 'mid'; P[t].append((q[1], q[2], r['i']))
for t in P: P[t] = [P[t][i] for i in g.permutation(len(P[t]))]
print('U', U, 'share', SH, 'most ordinary rows are %.2f times U;' % (min(4 * U, len(P['ord'])) / U), nm, 'mistakes to teach from; quiet rows', {t: len(x) for t, x in P.items()}); own = int(U * SH); base = P['ord'][:U - own]; rest = P['ord'][U - own:]
A = {'ordinary': base + rest[:own], 'families, twins': base + P['in'][:own // 2] + P['out'][:own - own // 2], 'families, no twins': base + P['in'][-own:], 'single mistakes': base + P['sgl'][:own // 10], 'disagreement': base + P['dis'][:own], 'ordinary, all or 4 x': P['ord'][:4 * U]}
A['shuffled labels'] = A['families, twins']
# ---- tests
POS = {int(l.split('\t')[0]): l.rstrip('\n').split('\t') for l in open('mist/pos.tsv')}; T = []   # (set, board, truth for the side to move, game group, pair id)
def child(F, u): b = chess.Board(F); b.push_uci(u); return b.fen()
def qk(F): b = chess.Board(F); return not b.is_check()
np_ = 0
for f in glob.glob('mist/s2.?'):
    for r in map(json.loads, open(f)):
        p = POS[r['id']]
        if p[1] != '1' or not r['big']: continue
        z = {x: q for x, q in r['j'].items()}; e = {x: ej([q[0][0], q[1][0]]) for x, q in z.items()}
        if e[r['b']] - e[r['m']] < .02: continue
        np_ += 1
        for x in (r['m'], r['b']): T.append(('mist' if quiet(child(p[9], x), z[x][0][1]) else 'mist, noisy', child(p[9], x), 1 - e[x], p[2], np_ if x == r['m'] else -np_))
for f in glob.glob('fam.[0-9]'):
    for l in open(f):
        q = json.loads(l)['seed']
        if q['part'] != 1: continue
        for z in q['nb']:
            for x in {q['m'], q['b'], z['r']['f'][1]} & set(z['j']):
                y = z.get('c', {}).get(x) or z['j'][x]
                if z.get('l_f', 0) >= .05 and qk(child(z['fen'], x)): T.append(('mist, neighbours', child(z['fen'], x), 1 - ej(y), q['op'], 0))
for f in glob.glob('mist/s1.?'):
    for r in map(json.loads, open(f)):
        p = POS[r['id']]
        if p[1] == '1' and quiet(p[9], r['m'][1]): T.append(('quiet turns', p[9], ej([r['p'][0], r['o'][0]]), p[2], 0))
z = np.load('tree.npz')
for F, a, b, o in zip(z['f'], z['a'], z['b'], z['o']):
    if qk(str(F)): T.append(('tree', str(F), (a + b) / 2, f'u{o}', 0))
B = {x for t in T for x in [t[1].split(' ')[0]]}
for a in A: A[a] = [r for r in A[a] if r[0].split(' ')[0] not in B]
# ---- numbers
allf = sorted({r[0] for a in A.values() for r in a}); ix = {F: i for i, F in enumerate(allf)}; X, v = acts(allf); Xt, vt = acts([t[1] for t in T]); st, stt = sg(v / KS), sg(vt / KS); y = np.array([t[2] for t in T]); print('boards', len(allf), 'tests', collections.Counter(t[0] for t in T))
def raw(F):
    """768 piece squares seen from the side to move"""
    R = np.zeros((len(F), 768), np.uint8)
    for i, x in enumerate(F):
        b = chess.Board(x); k = 0 if b.turn else 56
        for s, q in b.piece_map().items(): R[i, (0 if q.color == b.turn else 384) + (q.piece_type - 1) * 64 + (s ^ k)] = 127
    return R
X, Xt = np.c_[X, raw(allf)], np.c_[Xt, raw([t[1] for t in T])]
f32 = lambda x, s: np.c_[x.astype(np.float32) / 127, s.astype(np.float32), s.astype(np.float32) ** 2, (x[:, :1] * 0 + 1).astype(np.float32)]
# a planted misunderstanding: truth and labels both 8 hundredths higher for the side to move wherever it has a pawn on its 6th or 7th rank
def fact(F): b = chess.Board(F); return any((chess.square_rank(s) if b.turn else 7 - chess.square_rank(s)) >= 5 for s in b.pieces(1, b.turn))
fa = np.array([fact(F) for F in allf], float); ft = np.array([fact(t[1]) for t in T], float)
def fit(rows, plant=False, shuffle=False):
    j = np.array([ix[r[0]] for r in rows]); c = np.array([r[1] for r in rows], float); grp = np.unique([r[2] for r in rows], return_inverse=True)[1]; t = sg(c / KS) - st[j]
    if shuffle: t = g.permutation(t)
    if plant: t = t + .08 * fa[j]
    f = grp % 5; Z = f32(X[j], st[j]); GG = [Z[f == k].T @ Z[f == k] for k in range(5)]; GY = [Z[f == k].T @ t[f == k] for k in range(5)]; S, SY = sum(GG), sum(GY); D = np.eye(Z.shape[1]); D[-1, -1] = 0; best = None
    for al in np.logspace(0, 4.5, 10):
        e = sum(((Z[f == k] @ np.linalg.solve(S - GG[k] + al * D, SY - GY[k]) - t[f == k]) ** 2).sum() for k in range(5))
        if best is None or e < best[0]: best = e, al
    w = np.linalg.solve(S + best[1] * D, SY); out = f32(Xt, stt) @ w; net = 0
    for s in range(3): net = net + MLPRegressor(hidden_layer_sizes=(32,), alpha=1.0, learning_rate_init=5e-4, batch_size=256, early_stopping=True, validation_fraction=.1, n_iter_no_change=4, max_iter=40, random_state=s).fit(Z[:, :-1], 10 * t).predict(f32(Xt, stt)[:, :-1]) / 30
    return out, net, best[1]
sets = ('mist', 'mist, noisy', 'mist, neighbours', 'quiet turns', 'tree'); nam = np.array([t[0] for t in T]); grp = np.unique([t[3] for t in T], return_inverse=True)[1]
def cmp(d, b, s):
    """100 * sum(d) / sum(b) over set s, 95% by opening"""
    k = nam == s; u, i = np.unique(grp[k], return_inverse=True); a, c = np.bincount(i, d[k]), np.bincount(i, b[k]); q = g.multinomial(len(u), np.ones(len(u)) / len(u), 2000); return (100 * a.sum() / c.sum(), *np.percentile(100 * (q @ a) / (q @ c), [2.5, 97.5]))
R = {}
for a, rows in A.items(): o, n, al = fit(rows, shuffle=a == 'shuffled labels'); R[a] = {'ridge': o, 'net': n, 'mean': (o + n) / 2}; print(f'{a:22s} rows {len(rows)} alpha {al:.0f}', flush=True)
e0 = (stt - y) ** 2; pr = np.array([t[4] for t in T]); pm = {p: i for i, p in enumerate(pr) if p}; pp = [(pm[p], pm[-p]) for p in pm if p > 0 and -p in pm]
for m in ('mean', 'ridge', 'net'):
    print('== form', m); E = {a: (stt + R[a][m] - y) ** 2 for a in R}
    for s in [s for s in sets if (nam == s).any()]:
        print(f'  {s}: untouched net {1e4 * e0[nam == s].mean():.1f}e-4')
        for a in R: print(f'    {a:22s} less error than the untouched net %+.1f%% [%+.1f, %+.1f]; than ordinary %+.1f%% [%+.1f, %+.1f]' % (*cmp(e0 - E[a], e0, s), *cmp(E['ordinary'] - E[a], E['ordinary'], s)) + ('; twins against no twins %+.1f%% [%+.1f, %+.1f]' % cmp(E['families, no twins'] - E[a], E['families, no twins'], s) if a == 'families, twins' else ''))
    print('  better move put first by value alone: untouched %.1f%%, ' % (100 * np.mean([stt[i] > stt[j] for i, j in pp])) + ', '.join(f'{a} %.1f' % (100 * np.mean([(stt + R[a][m])[i] > (stt + R[a][m])[j] for i, j in pp])) for a in R) + f'  (n {len(pp)})')
for a in ('families, twins', 'ordinary'):
    o, n, _ = fit(A[a], plant=True); d = (o + n) / 2 - R[a]['mean']; k = ft > 0
    print(f'planted (8 hundredths where the mover has a pawn on its 6th or 7th; {100 * fa.mean():.0f}% of boards): {a}: learned {100 * (d[k].mean() - d[~k].mean()):.1f} of 8.0')
