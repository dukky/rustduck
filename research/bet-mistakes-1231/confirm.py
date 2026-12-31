"""confirm.py: the chosen groups on the set-aside turns and on 31,446 tree positions (searches of 5,000 nodes); planted group; Holm."""
import sys, glob, gzip, re
from multiprocessing import Pool
from scipy.stats import norm
import load as M, feats
from load import *
import groups as Gm
def rows(A, G, y_, a_, b_, v_, w_, cell_, o_, extra=None):
    global opi
    out = {}; T = {'square': (v_ - y_) ** 2, 'product': (v_ - a_) * (v_ - b_)}; T.update(extra or {}); g = np.random.default_rng(2); u, oi = np.unique(o_, return_inverse=True); Q = g.multinomial(len(u), np.ones(len(u)) / len(u), 1000)
    for n, f in G.items():
        r = [(w_ * f).sum() / w_.sum(), f.sum()]
        for t in T.values():
            x = ex(f, t, w_, cell_); d = [ex(f, t, w_ * q[oi], cell_) for q in Q]; s = np.std(d); r += [(w_ * f * t).sum() / (w_ * t).sum(), x, *np.percentile(d, [2.5, 97.5]), x / s if s else 0]
        out[n] = r
    return out
def ex(f, t, W, c):
    a = np.bincount(c, W * t * ~f, 24); n = np.bincount(c, W * ~f, 24); r = np.divide(a, n, out=np.zeros(24), where=n > 0); return ((W * f * t).sum() - (W * f * r[c]).sum()) / (W * t).sum()
pick = []
for l in open('out.groups.explore'):
    m_ = re.match(r'(.{44}).*? z +([-+][0-9.]+) \| loss', l)
    if m_ and float(m_[2]) >= 2: pick.append(m_[1].strip())
    elif '| value' in l and ' z ' in l and l.startswith('FOUND') and float(re.search(r'z +([-+][0-9.]+) \| loss', l)[1]) >= 2: pick.append(l.split('  ')[0].strip())
must = ['busy defender, present', 'busy defender, 2 or more', 'busy defender, used in the main line', 'pinned to king', 'pinned to a piece', 'pinned at all']
names = [n for n in Gm.G if n in pick or n[:44].strip() in pick or n in must]
H_ = held; G = {n: Gm.G[n][H_] for n in names}; pl = (((X[:, col['u_rim_knight']] + X[:, col['t_rim_knight']]) > 0) & (X[:, col['locked_pawns']] >= 2)); a, b = sg(yp / 82), sg(yo / 88)
R = rows(None, G, y[H_], a[H_], b[H_], v[H_], w[H_], cell[H_], opi[H_], {'loss, step 1': d1[H_]})
pe = e ** 2; pe = pe + pl * (.05 / .95 * (w * pe).sum() / (w * pl).sum()); zz = rows(None, {'planted': pl[H_]}, y[H_], y[H_], y[H_], y[H_] + np.sqrt(pe[H_]), w[H_], cell[H_], opi[H_])
# tree positions
n = len(open('../netgain/nodefens.txt').read().splitlines()); NF = open('../netgain/nodefens.txt').read().splitlines(); T = np.full((n, 2), np.nan)
for f in glob.glob('../netgain/truth.?'):
    for l in open(f):
        q = l.split()
        if len(q) == 3: T[int(q[0])] = float(q[1]), float(q[2])
o5 = np.array([l.split()[3] for l in open('../valceil/lab.5000')], float); of = {}
for l in gzip.open('../netgain/m2-sample.tsv.gz', 'rt'): q = l.rstrip('\n').split('\t'); of.setdefault(q[4], int(q[0]))
ok = np.array([f in of for f in NF]) & np.isfinite(T).all(1) & (np.abs(o5) < 3000)
if __name__ == '__main__':
    j = np.where(ok)[0]
    with Pool(2) as P: FF = P.map(feats.feats, [NF[i] for i in j], 200)
    Xt = np.array([[int(f[k]) for k in NAMES] for f in FF], float); at, bt = sg(T[j, 0] / 82), sg(T[j, 1] / 88); yt = (at + bt) / 2; kt = ks[int(np.argmin([((sg(o5[j] / k) - yt) ** 2).sum() for k in ks]))]; vt = sg(o5[j] / kt)
    s = (yt > .05) & (yt < .95) & (Xt[:, col['pieces']] >= 8); Xt, at, bt, yt, vt = Xt[s], at[s], bt[s], yt[s], vt[s]; ot = np.array([of[NF[i]] for i in j])[s]; np.savez('tree.npz', X=Xt, a=at, b=bt, v=vt, o=ot, f=np.array([NF[i] for i in j])[s])
    ct = np.digitize(Xt[:, col['npm']], [20, 36, 50]) * 6 + np.digitize(np.abs(yt - .5), [.08, .22]) * 2 + (Xt[:, col['captures']] >= 3)
    keep = M.X, M.S1; Gm.X = Xt; src = open('groups.py').read(); gs = src[src.index("G = {'busy"):src.index("if os.path.exists('found")].replace('us != 0', 'np.zeros(len(X), bool)'); env = dict(X=Xt, np=np, col=col); exec("c = lambda k: X[:, col[k]]\nei = lambda k, n=1: (c('u_' + k) >= n) | (c('t_' + k) >= n)\n" + gs, env); Gt = env['G']
    for r in json.load(open('found.json')): Gt['FOUND ' + r['name']] = np.all([(Xt[:, col[q]] > t) if z else (Xt[:, col[q]] <= t) for q, z, t in r['rule']], 0)
    Rt = rows(None, {n: Gt[n] for n in names if n in Gt}, yt, at, bt, vt, np.ones(len(yt)), ct, ot)
    print('set aside: %d turns, %d openings; tree: %d positions, scale %d, mean sq error x1e4 %.0f' % (H_.sum(), len(np.unique(opi[H_])), len(yt), kt, 1e4 * ((vt - yt) ** 2).mean()))
    ps = sorted((1 - norm.cdf(r[6]), n) for n, r in R.items()); ho = {}; hot = {}; mx = 0
    for i, (p, n) in enumerate(ps): mx = max(mx, p * (len(ps) - i)); ho[n] = mx
    for i, (p, n) in enumerate(sorted((1 - norm.cdf(r[6]), n) for n, r in Rt.items())): hot[n] = p * (len(Rt) - i)
    print('group | turns% | SET ASIDE square: share, excess [95%] Holm p | product: excess [95%] | step-1 loss: share, excess [95%] | TREE positions%, square: share, excess [95%] Holm p | product: excess')
    pc = lambda r, i: f'{100 * r[i]:.1f}, {100 * r[i + 1]:+.1f} [{100 * r[i + 2]:+.1f}, {100 * r[i + 3]:+.1f}]'
    for n, r in sorted(R.items(), key=lambda q: -q[1][6]):
        t = Rt.get(n); print(f'{n[:62]} | {100 * r[0]:.1f} | {pc(r, 2)} p {ho[n]:.3f} | {pc(r, 7)} | {pc(r, 12)} | ' + (f'{100 * t[0]:.1f}, {pc(t, 2)} p {min(1, hot[n]):.3f} | {pc(t, 7)}' if t else '-'))
    r = zz['planted']; print('planted', f'{100 * r[0]:.1f} | {pc(r, 2)}')
