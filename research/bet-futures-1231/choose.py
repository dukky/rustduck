"""choose.py MAIN K [NETS]: test 1. Choosers out of fold, judged by the outside engines."""
import sys, os
import numpy as np, torch
from torch import nn
from multiprocessing import Pool
from lib import *
torch.set_num_threads(1)
def choosers(X, dv, fold, w=None):
    """difference in the mover's expected score, out of fold: mean of ridge and five small nets"""
    A, B = X[::2], X[1::2]; out = np.zeros(len(dv))
    for f in range(5):
        tr, te = np.flatnonzero(fold != f), np.flatnonzero(fold == f); both = np.vstack([A[tr], B[tr]]); mu, sd = both.mean(0), both.std(0) + 1e-6; use = both.std(0) > 1e-6
        a, b = ((A - mu) / sd)[:, use].astype('f4'), ((B - mu) / sd)[:, use].astype('f4'); np.clip(a, -8, 8, a); np.clip(b, -8, 8, b); D_ = (a - b).astype('f8'); y = dv[tr]
        # ridge; its strength by four inner parts
        inner = tr % 4; best = None
        for lam in (30, 100, 300, 1000, 3000):
            e = 0
            for q in range(4):
                i, j = tr[inner != q], tr[inner == q]; c = np.linalg.solve(D_[i].T @ D_[i] + lam * np.eye(D_.shape[1]), D_[i].T @ dv[i]); e += ((D_[j] @ c - dv[j]) ** 2).sum()
            if best is None or e < best[0]: best = (e, lam)
        c = np.linalg.solve(D_[tr].T @ D_[tr] + best[1] * np.eye(D_.shape[1]), D_[tr].T @ y); lin = D_[te] @ c; net = 0
        for seed in range(5):
            torch.manual_seed(seed * 7 + f); rng = np.random.default_rng(seed); p = rng.permutation(tr); va, t2 = p[:len(p) // 6], p[len(p) // 6:]
            m = nn.Sequential(nn.Linear(a.shape[1], 32), nn.ReLU(), nn.Linear(32, 1, bias=False)); sk = nn.Linear(a.shape[1], 1, bias=False); nn.init.zeros_(sk.weight)
            o = torch.optim.AdamW([*m.parameters(), *sk.parameters()], 2e-3, weight_decay=.3); ta, tb, ty = map(torch.from_numpy, (a, b, dv.astype('f4'))); g = lambda i: (m(ta[i]) - m(tb[i]) + sk(ta[i]) - sk(tb[i]))[:, 0]
            bst = (9e9, None); bad = 0
            for ep in range(60):
                q = rng.permutation(t2)
                for k in range(0, len(q) - 127, 128):
                    i = q[k:k + 128]; l = ((g(i) - ty[i]) ** 2).mean() * 50; o.zero_grad(); l.backward(); o.step()
                with torch.no_grad(): v = float(((g(va) - ty[va]) ** 2).mean())
                if v < bst[0]: bst = (v, g(te).detach().numpy().copy()); bad = 0
                else: bad += 1
                if bad > 7: break
            net = net + bst[1] / 5
        out[te] = (lin + net) / 2
    return out
def work(a): return a[0], choosers(*a[1:])
if __name__ == '__main__':
    name, K = sys.argv[1], float(sys.argv[2]); nets = sys.argv[3] if len(sys.argv) > 3 else None
    r, X = load(name); r = np.array(r); J = judges(name, len(r)); over = r['replies'] == 0
    J[over] = np.where(r['check'][over] == 1, 0., .5)[:, None]
    good = ~np.isnan(J).any(1); good = np.repeat(good[::2] & good[1::2], 2); idx = np.flatnonzero(good); r, J = r[idx], J[idx]
    mv = 1 - J; own = 1 - logistic(r['deep'] / K); dv = own[::2] - own[1::2]; game = r['game'][::2]
    # positions seen in two games stay in one part: join the games
    par = {g: g for g in np.unique(game)}
    def top(g):
        while par[g] != g: g = par[g]
        return g
    seen = {}
    for k, g in zip(r['key'], r['game']): par[top(g)] = top(seen.setdefault(k, g))
    group = np.array([top(g) for g in game]); fold = np.array([hash((int(g) * 2654435761) % 2**32) % 5 for g in group])
    ev = bits(r['ev'], 10); T = summary(r['board'], ev); c = cells(r, K); rng = np.random.default_rng(3)
    a = np.lexsort((rng.random(len(c)), c)); z = np.lexsort((rng.random(len(c)), c)); Sh = T.copy(); Sh[a] = T[z]
    base = base_features(r, K); s1 = scores(r['s'][:, 0])(K); s4 = scores(*r['s'].T, r['after'])(K); lg = scores(r['long'])(K); pick = scores(r['pick'])(K)
    arms = {'base': base, 'true': np.hstack([base, T]), 'shuffled': np.hstack([base, Sh]), 's1': np.hstack([base, s1]), 's4': np.hstack([base, s4]), 's4+true': np.hstack([base, s4, T]), 's4+shuffled': np.hstack([base, s4, Sh]),
            's1+true': np.hstack([base, s1, T]), 'long': np.hstack([base, lg]), 'pick': np.hstack([base, pick]), 'pick+true': np.hstack([base, pick, T])}
    if nets:
        g = lambda j: np.load(f'{nets}/{j}.npz'); P = summary(r['board'], g('f:ev:1:0:1')['z'][idx].astype('f4')); PS = summary(r['board'], g('f:evshuf:1:0:1')['z'][idx].astype('f4')); s = g('f:score:1:0:0')['s'][idx]; pv = np.stack([logistic(s), np.clip(s, -6, 6)], 1).astype('f4')
        arms |= {'pred': np.hstack([base, P]), 'pred-shuf': np.hstack([base, PS]), 'pscore': np.hstack([base, pv]), 'pscore+pred': np.hstack([base, pv, P]), 'pscore+pred-shuf': np.hstack([base, pv, PS]), 'pick+pred': np.hstack([base, pick, P]), 'pick+pscore': np.hstack([base, pick, pv]), 'pick+pscore+pred': np.hstack([base, pick, pv, P])}
    with Pool(int(os.environ.get("P", 4))) as pool:
        got = dict(pool.imap_unordered(work, [(k, v, dv, fold) for k, v in arms.items()]))
        v = mv.mean(1); d = v[::2] - v[1::2]; wrong = np.where(got['base'] >= 0, d < 0, d > 0); rng = np.random.default_rng(9)
        pt = np.where(wrong & (rng.random(len(d)) < .3), np.sign(d), 0); q = np.zeros((len(r), 1), 'f4'); q[::2, 0] = pt / 2; q[1::2, 0] = -pt / 2
        got |= dict([work(('planted', np.hstack([base, q]), dv, fold))])
    d0, d1 = mv[::2, 0] - mv[1::2, 0], mv[::2, 1] - mv[1::2, 1]
    lost = lambda c: (np.where(d0 > 0, 1, -1) * d1 / 2 + np.where(d1 > 0, 1, -1) * d0 / 2 - np.where(c >= 0, 1, -1) * d) / 2  # best named by one judge, measured by the other
    L = lost(got['base']); n = len(d); np.savez('choose.npz', L=L, d=d, game=group, **got)
    print(f'{n} pairs, {len(np.unique(group))} games; scale {K}; lost score of base {100 * L.mean():.3f} hundredths a pair; always A {100 * lost(np.ones(n)).mean():.3f}; own deep value {100 * lost(dv).mean():.3f}; the wider gap {100 * abs(d).mean():.2f}')
    print('arm | lost, hundredths | removed, % [95%] | choices changed | made better / worse, hundredths')
    for k in [*arms, 'planted']:
        l = lost(got[k]); x = L - l; m, lo, hi = boot(x, L, group); print(f'{k} | {100 * l.mean():.3f} | {100 * m:+.1f} [{100 * lo:+.1f}, {100 * hi:+.1f}] | {100 * (x != 0).mean():.1f}% | {100 * np.maximum(x, 0).mean():.3f} / {-100 * np.minimum(x, 0).mean():.3f}')
    print('between arms, share of the lost score of base')
    for a, b in [('true', 'shuffled'), ('s4+true', 's4'), ('s4+true', 's4+shuffled'), ('true', 's4'), ('true', 'long'), ('long', 's1'), ('pick+true', 'pick'), ('s1+true', 's1')] + ([('pred', 'shuffled'), ('pred', 'pred-shuf'), ('pscore', 'base'), ('pscore', 'pred'), ('pscore+pred', 'pscore'), ('pscore+pred', 'pscore+pred-shuf'), ('pick+pred', 'pick'), ('pick+pscore+pred', 'pick+pscore')] if nets else []):
        m, lo, hi = boot(lost(got[b]) - lost(got[a]), L, group); print(f'{a} over {b}: {100 * m:+.1f} [{100 * lo:+.1f}, {100 * hi:+.1f}]')
