"""teach.py DIR: question 3 in its reduced form. Training sets from the measured streams, a correction on the frozen net's inner numbers, tested on rating-game turns of other openings against the judges (pos.tsv, s1.* of bet-mistakes-1231 in mist/).
T: distinct flagged mistakes of the challenger as triples (the turn, after the wrong move, after the better one); D the same from R+; TA, DA: everything the two streams scored, 5,000-node looks included; all from one budget. P: self-play with deep labels, and Tq, Dq: triples from streams cut at P's budget.
Positions in check, with a capture or promotion as best move, or a mate score are left out everywhere. The planned full version is in the history of this file."""
import sys, json, glob, os, subprocess, zlib, numpy as np, chess
from distinct import load
d = sys.argv[1]; K = 142; rng = np.random.default_rng(3); sgm = lambda x: 1 / (1 + np.exp(-np.clip(np.asarray(x, float), -40 * K, 40 * K) / K)); lg = lambda x, k: 1 / (1 + np.exp(-np.asarray(x, float) / k))
def quiet(fen, mv, c=0):
    b = chess.Board(fen); m = chess.Move.from_uci(mv) if mv and mv != '0000' else None
    return m is not None and b.is_legal(m) and not b.is_check() and not b.is_capture(m) and not m.promotion and abs(c) < 2900
def after(fen, m): b = chess.Board(fen); b.push_uci(m); return b.fen()
def stream(n):
    """records in stream order, interleaving the workers by cost, with running cost"""
    out = []
    for f in sorted(glob.glob(f'{d}/{n}.*')):
        R, W = load(f); k = 0.0; tot = sum(W.values()) + sum(r['s'] + r.get('n', 0) for r in R); w = sum(W.values()) / max(1, len(R))
        for r in R: k += r['s'] + r.get('n', 0) + w; out.append((k, r))
    nf = len(glob.glob(f'{d}/{n}.*')); out.sort(key=lambda x: x[0]); return [(k * nf, r) for k, r in out]
def triples(S, B, every=False):
    X = []
    for k, r in S:
        if k > B: break
        if 'd' in r:
            fl = r.get('dist')
            if fl or every: X.append((r['g'], r['fen'], r['v'], r['b']))
            if r['b'] != r['m'] and (fl or every): X += [(r['g'], after(r['fen'], r['m']), -r['vm'], r['bm']), (r['g'], after(r['fen'], r['b']), -r['vb'], r['bb'])]
        elif every: X.append((r['g'], r['fen'], r['c'], r['m']))
    return [x for x in X if quiet(x[1], x[3], x[2])]
def acts(fens):
    h = zlib.crc32('\n'.join(fens).encode()); f = f'cache/{h:08x}.npz'; os.makedirs('cache', exist_ok=True)
    if not os.path.exists(f):
        open('cache/fens', 'w').write('\n'.join(fens) + '\n'); A = np.zeros((len(fens), 1024), np.uint8); v = np.zeros(len(fens), np.int32); b = np.zeros(len(fens), np.int8); p = subprocess.Popen(['./acts'], stdin=-1, stdout=-1, text=True); p.stdin.write('acts cache/fens\nquit\n'); p.stdin.flush(); i = 0
        for l in p.stdout:
            if len(l) > 2000: q = l.split(); b[i], v[i], A[i] = int(q[0]), int(q[1]), np.frombuffer(bytes.fromhex(q[2]), np.uint8); i += 1
        assert i == len(fens), (i, len(fens)); np.savez(f, A=A, v=v, b=b)
    z = np.load(f); return z['A'], z['v'], z['b']
def feat(A, b):
    """inner numbers, and the same summed with a coarse phase split"""
    A = A.astype(np.float32) / 32; m = (b >= 4)[:, None]; return np.hstack([A * m, A * ~m, np.eye(8, dtype=np.float32)[b]])
CAL = [1.0, 0.0]
def base(v): return sgm(np.asarray(v) * CAL[0]) + CAL[1]
class Set:
    def __init__(s, X): s.X = X; s.g = [x[0] for x in X]; s.A, s.v, s.b = acts([x[1] for x in X]); s.y = sgm([x[2] for x in X]); s.r = s.y - base(s.v)
LAM = np.logspace(1, 6, 11)
def ridge(s, y=None):
    y = s.r if y is None else y; n = 2056; M = np.zeros((n, n)); q = np.zeros(n)
    for i in range(0, len(y), 20000): F = feat(s.A[i:i + 20000], s.b[i:i + 20000]).astype(float); M += F.T @ F; q += F.T @ y[i:i + 20000]
    w, Q = np.linalg.eigh(M); c = Q.T @ q; return [Q @ (c / (np.maximum(w, 0) + l)) for l in LAM]
def apply(s, W): 
    out = [np.zeros((len(s.v), len(LAM)))]
    for i in range(0, len(s.v), 20000): out[0][i:i + 20000] = feat(s.A[i:i + 20000], s.b[i:i + 20000]) @ np.array(W).T
    return out[0]
def mlp(s, y, V, yv, outs):
    """tiny net, 32 hidden, epochs chosen on the validation positions; None = no epoch helped, correction 0"""
    from sklearn.neural_network import MLPRegressor
    F = lambda q: feat(q.A, q.b); X, Xv, O = F(s), F(V), [F(q) for q in outs]; sd = .05; m = MLPRegressor(hidden_layer_sizes=(32,), alpha=1e-2, learning_rate_init=3e-4, batch_size=256, random_state=1); best = ((yv ** 2).mean(), [np.zeros(len(q.v)) for q in outs])
    for ep in range(12):
        o = np.random.default_rng(ep).permutation(len(y)); m.partial_fit(X[o], y[o] / sd); pv = m.predict(Xv) * sd; 
        for c in (.25, .5, 1.):
            e = ((yv - c * pv) ** 2).mean()
            if e < best[0]: best = (e, [c * m.predict(x) * sd for x in O])
    return best[1]
if __name__ == '__main__':
    SC, SD = stream('C'), stream('Rp'); B = min(SC[-1][0], SD[-1][0]); T, D = triples(SC, B), triples(SD, B); TA, DA = triples(SC, B, True), triples(SD, B, True)
    if len(sys.argv) > 2 and sys.argv[2] == 'count': print(f'budget {B / 1e6:.0f}M, positions T {len(T)} D {len(D)}, label nodes for P {B / len(T) - 5000:.0f}'); sys.exit()
    PR = lambda *k: [x for x in [(r['g'], r['fen'], r['v'], r['b']) for i in k for r in map(json.loads, open(f'{d}/P.{i}')) if 'P' in r] if quiet(x[1], x[3], x[2])]; PP, Pt = PR(1, 2, 3), PR(4); BP = B * sum(sum(1 for _ in open(f'{d}/P.{i}')) for i in (1, 2, 3)) * 215222 / B
    TQ, DQ = triples(SC, BP), triples(SD, BP)
    GV = [(r['g'], r['fen'], r['v'], r['b']) for _, r in stream('G') if 'd' in r]; GV = [x for x in GV if quiet(x[1], x[3], x[2])]
    from collections import defaultdict
    PO = {int(l.split('\t')[0]): l.rstrip('\n').split('\t') for l in open('mist/pos.tsv')}; J1 = {r['id']: r for a in range(4) for r in map(json.loads, open(f'mist/s1.{a}'))}
    TT = [{'g': q[2], 'fen': q[9], 'w': float(q[3]), 'p': J1[i]['p'][0], 'pb': J1[i]['p'][1], 'o': J1[i]['o'][0], 'ob': J1[i]['o'][1]} for i, q in PO.items() if i in J1 and (int(q[2], 16) % 10 >= 6 or int(q[2], 16) % 10 < 2) and not chess.Board(q[9]).is_check()]; WT = np.array([r['w'] for r in TT]); WT = np.minimum(WT, np.quantile(WT, .99)); tq = np.array([quiet(r['fen'], r['pb'], r['p']) and quiet(r['fen'], r['ob'], r['o']) for r in TT]); X = [(r['g'], r['fen'], 0, '') for r in TT]; Y = (lg([r['p'] for r in TT], 82) + lg([r['o'] for r in TT], 88)) / 2
    keyt = {' '.join(r['fen'].split()[:2]) for r in TT}; cut = lambda S: [x for x in S if ' '.join(x[1].split()[:2]) not in keyt]; T, D, TA, DA, PP, TQ, DQ = map(cut, (T, D, TA, DA, PP, TQ, DQ))
    print(f'budget {B / 1e6:.0f}M; positions T {len(T)} D {len(D)} P {len(PP)} TA {len(TA)} DA {len(DA)}; validation {len(GV)}, test {len(TT)} of which quiet {tq.sum()}, ordinary {len(Pt)}')
    vs = Set(GV); a = min(np.arange(.4, 1.3, .02), key=lambda a: np.var(vs.y - sgm(vs.v * a))); CAL[:] = [float(a), float((vs.y - sgm(vs.v * a)).mean())]; print('calibration of the frozen value on the validation positions: scale %.2f, shift %+.4f; error before %.2f' % (*CAL, 1e4 * (vs.r ** 2).mean()))
    ts, vs, os_ = Set(X), Set(GV), Set(Pt); rt = Y - base(ts.v); print('mean squared error x1e4 of the frozen value: test quiet %.2f all %.2f, ordinary %.2f' % (1e4 * np.average(rt[tq] ** 2, weights=WT[tq]), 1e4 * np.average(rt ** 2, weights=WT), 1e4 * (os_.r ** 2).mean()))
    print(f'budget of P {BP / 1e6:.0f}M'); A = {'T': T, 'D': D, 'TA': TA, 'DA': DA, 'P': PP, 'Tq': TQ, 'Dq': DQ}; sets = {k: Set(v) for k, v in A.items()}; RIV = {'T': 'D', 'TA': 'DA', 'Tq': 'PD', 'Dq': 'P', 'D': '', 'DA': '', 'P': ''}; RV = lambda k: {'T': ['D'], 'TA': ['DA'], 'Tq': ['P', 'Dq'], 'Dq': ['P']}.get(k, [])
    for k, s in sets.items(): print(f'{k}: {len(s.r)}, labels off the frozen value by {1e4 * (s.r ** 2).mean():.1f}, mean {100 * s.r.mean():+.2f}')
    gt = np.unique([x[0] for x in X], return_inverse=True)[1]; go = np.unique([x[0] for x in Pt], return_inverse=True)[1]
    def boot(num, den, g, m=1000): a, b = np.bincount(g, num), np.bincount(g, den); i = rng.integers(0, len(a), (m, len(a))); return np.percentile(a[i].sum(1) / b[i].sum(1) * 100, [2.5, 97.5])
    def run(y, yv, yt, yo, names, tag, net=True):
        C = {}
        for k in names:
            s = sets[k.strip('~')]; W = ridge(s, y[k]); ev = ((yv[:, None] - apply(vs, W)) ** 2).mean(0); j = int(np.argmin(ev)); C[k, 'ridge'] = (apply(ts, [W[j]] * len(LAM))[:, 0], apply(os_, [W[j]] * len(LAM))[:, 0], LAM[j])
            if net and len(s.r) < 120000: q = mlp(s, y[k], vs, yv, [ts, os_]); C[k, 'net'] = (q[0], q[1], 0)
        for (k, m), (ct, co, l) in C.items():
            e, e0, o, o0 = WT * (yt - ct) ** 2, WT * yt ** 2, (yo - co) ** 2, yo ** 2; z = [f'{tag} {m} {k} (penalty {l:.0f}):']
            for nm, w in (('game quiet', tq), ('game all', tq | True)): b = boot((e0 - e) * w, e0 * w, gt); z.append(f'{nm} error -{100 * ((e0 - e) * w).sum() / (e0 * w).sum():.2f}% [{b[0]:.2f}, {b[1]:.2f}]')
            b = boot(o0 - o, o0, go); z.append(f'ordinary -{100 * (o0 - o).sum() / o0.sum():.2f}% [{b[0]:.2f}, {b[1]:.2f}]')
            for r in RV(k):
                if (r, m) in C: f = WT * (yt - C[r, m][0]) ** 2; b = boot((f - e) * tq, f * tq, gt); fo = (yo - C[r, m][1]) ** 2; c = boot(fo - o, fo, go); z.append(f'against {r}: {100 * ((f - e) * tq).sum() / (f * tq).sum():+.2f}% [{b[0]:+.2f}, {b[1]:+.2f}], ordinary {100 * (fo - o).sum() / fo.sum():+.2f}% [{c[0]:+.2f}, {c[1]:+.2f}]')
            print(' | '.join(z), flush=True)
        return C
    run({k: s.r for k, s in sets.items()}, vs.r, rt, os_.r, list(sets), 'real')
    run({k: rng.permutation(sets[k].r - sets[k].r.mean()) for k in ('TA', 'DA')}, vs.r, rt, os_.r, ['TA', 'DA'], 'shuffled labels', False)
    from feats import feats; from multiprocessing import Pool
    with __import__('multiprocessing').get_context('fork').Pool(1) as Q: FF = {k: Q.map(feats, [x[1] for x in v], 100) for k, v in (('TA', A['TA']), ('DA', A['DA']), ('t', X), ('v', GV), ('o', Pt))}
    K_ = [k for k in FF['TA'][0]]; c = {}
    for k in K_:
        for th in (1, 2, 3):
            a, b, t = (np.mean([f[k] >= th for f in FF[z]]) for z in ('TA', 'DA', 't'))
            if t >= .02 and a >= .02 and b > 0 and a < .5: c[k, th] = a / b
    (k, th), q = max(c.items(), key=lambda x: x[1]); I = {z: np.array([f[k] >= th for f in FF[z]]) * .06 for z in FF}; print(f'planted: +6 hundredths where {k} >= {th}: {100 * (I["TA"] > 0).mean():.1f}% of TA, {100 * (I["DA"] > 0).mean():.1f}% of DA, {100 * (I["t"] > 0).mean():.1f}% of the test')
    run({z: sets[z].r + I[z] for z in ('TA', 'DA')}, vs.r + I['v'], rt + I['t'], os_.r + I['o'], ['TA', 'DA'], 'planted', False)
