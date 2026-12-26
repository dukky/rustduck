"""Fit the move probability model of docs/budget-search.md. Needs numpy (analysis only, not part of the engine).

budget_fit.py <sample file>... : columns as written by src/budgetprobe.rs; `P <opening>` lines head each position."""
import sys, numpy as np
C = ('rate depth idx seen node stage ev see best caph hist cont exempt check improving ttpv ttmove ttsays childsays '
     'childdepth fromatt toatt full gone childev red beats nodes stopped').split()

def load(files):
    X, g, cur = [], [], 0
    for f in files:
        for l in open(f):
            if l[0] == 'P': cur = int(l[2:]); continue
            r = l.split()
            if len(r) == len(C): X.append(tuple(map(int, r))); g.append(cur)
    X = np.array(X, dtype=np.int64); ok = X[:, C.index('stopped')] == 0
    return {c: X[ok, i].astype(np.float64) for i, c in enumerate(C)}, np.array(g)[ok]

BD = [(1, 1), (2, 2), (3, 4), (5, 7), (8, 64)]          # depth bands of the eval and exchange terms

def feats(d, late):
    """Terms known before the move is made; `late` adds the static result after it."""
    F, q = {}, d['stage'] == 3; ex = d['stage'] == 2; good = d['stage'] == 1; bad = d['stage'] == 4
    ls, ld = np.log2(d['seen']), np.log2(d['depth'])
    for n, nm in enumerate(('pv', 'cut', 'all')):
        F['c_' + nm] = 1.0 * (d['node'] == n); F['seen_' + nm] = ls * (d['node'] == n)
    F['depth'] = ld
    F['exempt'] = ex; F['good'] = good; F['bad'] = bad
    ev, see = np.clip(d['ev'], -600, 600) / 100, np.clip(d['see'], -900, 900) / 100
    ce = np.clip(d['childev'], -600, 600) / 100
    for a, b in BD:
        m = (d['depth'] >= a) & (d['depth'] <= b)
        F[f'ev{a}'] = ev * m; F[f'see{a}'] = np.minimum(see, 0) * m
        if late: F[f'ce{a}'] = ce * m
    F['win'] = np.maximum(see, 0)
    F['hist'] = d['hist'] / 16384; F['cont'] = d['cont'] / 16384; F['caph'] = d['caph'] / 16384
    F['check'] = d['check']; F['improving'] = d['improving']; F['ttpv'] = d['ttpv']; F['nohash'] = 1 - d['ttmove']
    F['near'] = np.clip(d['best'], -300, 0) / 100
    gap = np.clip(d['depth'] - 1 - d['childdepth'], 0, 8)
    for v in (1, 2, 3):
        m = d['childsays'] == v; F[f'tt{v}'] = d['ttsays'] == v; F[f'ch{v}'] = 1.0 * m; F[f'chgap{v}'] = gap * m
    F['escape'] = (d['fromatt'] == 1) & (d['toatt'] == 0); F['full'] = d['full'] / 22
    return list(F), np.column_stack([np.asarray(v, float) for v in F.values()])

def logit(X, y, l2=3.0, it=30):
    w = np.zeros(X.shape[1])
    for _ in range(it):
        p = 1 / (1 + np.exp(-np.clip(X @ w, -30, 30)))
        g = X.T @ (p - y) + l2 * w; H = (X * (p * (1 - p))[:, None]).T @ X + l2 * np.eye(len(w))
        s = np.linalg.solve(H, g); w -= s
        if abs(s).max() < 1e-5: break
    return w

def rust(name, w):
    g = lambda k: int(round(w.get(k, 0) / np.log(2) * 1024))
    a = lambda *k: '[' + ', '.join(str(g(x) if x else 0) for x in k) + ']'
    b = [x[0] for x in BD]
    return f'''pub(crate) const {name}: Weights = Weights {{
    node: {a('c_pv', 'c_cut', 'c_all')},
    class: {a('', 'exempt', 'good', 'bad')},
    seen: {a('seen_pv', 'seen_cut', 'seen_all')},
    depth: {g('depth')},
    eval: {a(*[f'ev{x}' for x in b])},
    loss: {a(*[f'see{x}' for x in b])},
    child: {a(*[f'ce{x}' for x in b])},
    gain: {g('win')},
    near: {g('near')},
    history: {g('hist')},
    continuation: {g('cont')},
    capture_history: {g('caph')},
    check: {g('check')},
    improving: {g('improving')},
    was_pv: {g('ttpv')},
    no_hash_move: {g('nohash')},
    escape: {g('escape')},
    table: {a('', 'tt1', 'tt2', 'tt3')},
    child_table: {a('', 'ch1', 'ch2', 'ch3')},
    child_gap: {a('', 'chgap1', 'chgap2', 'chgap3')},
    full: {g('full')},
}};
'''

def auc(z, y):
    o = np.argsort(z, kind='stable'); r = np.empty(len(z)); r[o] = np.arange(1, len(z) + 1); n = y.sum()
    return (r[y == 1].sum() - n * (n + 1) / 2) / (n * (len(y) - n))

def loss(z, y): return np.mean(np.logaddexp(0, np.where(y == 1, -z, z))) / np.log(2)

if __name__ == '__main__':
    d, g = load(sys.argv[1:]); y = d['beats']; tr = g % 2 == 0; te = ~tr
    print('rows', len(y), 'beats alpha', y.mean())
    base = np.column_stack([np.ones(len(y)), d['node'] == 1, d['node'] == 0, np.log(d['seen']), np.log(d['depth']), np.log(d['seen']) * np.log(d['depth'])]).astype(float)
    w = logit(base[tr], y[tr]); z = base[te] @ w
    print(f'rank, depth, node type      auc {auc(z, y[te]):.4f} bits {loss(z, y[te]):.5f}')
    for late in (False, True, None):                       # None: after the move, without what the table says about the child
        n, X = feats(d, late is not False)
        if late is None: k = [i for i, a in enumerate(n) if a[:2] != 'ch' or a == 'check']; n, X = [n[i] for i in k], X[:, k]
        w = logit(X[tr], y[tr]); z = X[te] @ w
        print(f'model late={late}            auc {auc(z, y[te]):.4f} bits {loss(z, y[te]):.5f}')
        print(' '.join(f'{a}={b / np.log(2):+.2f}' for a, b in zip(n, w)))
        for lo in range(-14, 3, 2):
            b = z / np.log(2); m = (b >= lo) & (b < lo + 2)
            if m.sum() > 200: print(f'  log2 odds {lo:4d}: n {m.sum():7d} said {(1 / (1 + np.exp(-z[m]))).mean():.5f} was {y[te][m].mean():.5f}')
        out = globals().setdefault('OUT', []); out.append(rust({False: 'BEFORE', True: 'AFTER', None: 'AFTER_PLAIN'}[late], dict(zip(n, logit(X, y)))))
    open('budget_weights.rs', 'w').write('''//! Written by scripts/diag/budget_fit.py: log2 odds that a move beats alpha,
//! in 1/1024 bit, before the move is made and with the static result after it.
pub(crate) struct Weights {
''' + ''.join(f'    pub(crate) {k}: {t},\n' for k, t in [('node', '[i32; 3]'), ('class', '[i32; 4]'), ('seen', '[i32; 3]'), ('depth', 'i32'),
        ('eval', '[i32; 5]'), ('loss', '[i32; 5]'), ('child', '[i32; 5]')] + [(k, 'i32') for k in 'gain near history continuation capture_history check improving was_pv no_hash_move escape'.split()]
        + [('table', '[i32; 4]'), ('child_table', '[i32; 4]'), ('child_gap', '[i32; 4]'), ('full', 'i32')]) + '}\n\n' + '\n'.join(OUT))
    try:
        from sklearn.ensemble import HistGradientBoostingClassifier as H
        A = np.column_stack([d[c] for c in C[1:23] + ['childev']])
        h = H(max_iter=300, learning_rate=.06, max_leaf_nodes=31, min_samples_leaf=200).fit(A[tr], y[tr])
        p = np.clip(h.predict_proba(A[te])[:, 1], 1e-9, 1 - 1e-9); z = np.log(p / (1 - p)); print(f'ceiling, boosted trees      auc {auc(z, y[te]):.4f} bits {loss(z, y[te]):.5f}')
    except ImportError: pass
