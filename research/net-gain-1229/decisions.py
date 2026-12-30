"""decisions.py: the offline decision tables again, from what the search really did (rules.?, written by the engine with `Dump`), beside the reconstruction with fixed margins that measure.py used.
A decision is wrong when the outside engines' value lies on the other side of beta; its cost is the distance in expected score. Rates for the net that did not play: its value against the same logged threshold."""
import io, contextlib, glob, collections
src = open('measure.py').read()
with contextlib.redirect_stdout(io.StringIO()): exec(src[:src.index("print('nodes: squared error")])
OLD = {1: 60, 2: 120, 3: 180, 4: 270, 5: 360, 6: 450, 7: 540}; L = []; seen = {}; miss = bad = 0; acted_f = set()
rows = [l.rstrip('\n').split(' | ') for f in sorted(glob.glob('rules.?')) for l in open(f) if ' = ' in l]
for a, fen in rows:
    w = a.split()
    if w[3] == 'f': acted_f.add((w[0], w[1], w[4], w[5], w[6], fen))
for a, fen in rows:
    tr, p, _, r, d, pl, al_, be_, over, thr, so, sn, net, act = a.split()
    if r == 'f': continue
    key_ = (tr, p, r, fen)
    if key_ in seen: continue                     # the first visit of a position by a rule, as in nodes.py
    seen[key_] = 1; i = ix.get(fen)
    if i is None or not np.isfinite(t[i]): miss += 1; continue
    if abs(int(be_)) > 1500 or int(be_) - int(al_) > 1: continue
    x = [int(so), int(sn)][int(net)]; fire = x >= int(thr) if over == '1' else x <= int(thr); bad += fire != (act == '1')
    L.append(('ZVUFS'.index(r), int(d), tr == 'new', int(al_), int(be_), int(over), int(thr), int(so), int(sn), int(net), act == '1', (tr, p, d, pl, al_, fen) in acted_f, i, int(p)))
A = np.array(L, float); r, d, tr, al_, be_, over, thr, so, sn, net, act, factd, i, p = A.T; i = i.astype(int); tr = tr.astype(int)
u, inv = np.unique([P[int(x)][4] for x in p], return_inverse=True); y = t[i]; kt = np.array(k)[tr]; B = sg(be_ * kt)
S = [so * k[0] / kt, sn * k[1] / kt]; cost = 100 * np.abs(y - B)
print(len(A), 'logged decisions; no truth for', miss, '; logged action other than value against threshold:', bad)
F = lambda n, T: np.where(over == 1, S[n] >= T, S[n] <= T)
wrong_ = np.where(over == 1, y < B, y >= B)
OT = np.where(r == 1, be_ + np.array([OLD.get(int(x), 0) for x in d]), np.where(r == 3, al_ - 75 - 50 * d, np.where(r == 0, thr, thr)))   # the old reconstruction (futility: v + 75 + 50 d <= alpha; null and stand pat as the engine)
print('rule: nodes | the net that played: fires really, reconstructed, differ | wrong of fired, cost per 100 nodes: old net, new net, less +-95% (real) | the same reconstructed')
def row(nm, w):
    if w.sum() < 60: return
    o = []; me = np.where(net == 1, F(1, thr), F(0, thr)); re = np.where(net == 1, F(1, OT), F(0, OT)); s = f'{nm:30s} {int(w.sum()):6d} | {100 * me[w].mean():5.1f} {100 * re[w].mean():5.1f} {100 * (me != re)[w].mean():5.1f}% |'
    for T in (thr, OT):
        a, b = F(0, T) & w, F(1, T) & w; g = (cost * wrong_ * (a.astype(float) - b.astype(float)))[w]; m = g.mean(); q_ = np.bincount(inv[w], g - m, len(u)); c = 1.96 * np.sqrt((q_ ** 2).sum()) / w.sum()
        s += f' {100 * wrong_[a].mean():4.1f} {100 * wrong_[b].mean():4.1f}%  {100 * (cost * wrong_ * a)[w].mean():6.1f} {100 * (cost * wrong_ * b)[w].mean():6.1f}  {100 * m:+5.1f} +-{100 * c:4.1f} |'
    print(s)
for n, nm in enumerate(('razoring', 'reverse futility', 'null move entry', 'futility of quiets', 'stand pat')):
    row(nm, r == n)
    if n in (0, 1, 3): [row(f'   depth {x}', (r == n) & (d == x)) for x in range(1, 9)]
w = r == 3; print(f'futility: threshold met at {100 * act[w].mean():.1f}% of nodes, a quiet really taken away at {100 * factd[w].mean():.1f}%, at {100 * factd[w & (act == 1)].mean():.1f}% of those that met it; never elsewhere: {int((factd[w] > act[w]).sum())}')
g = w & (factd == 1); print(f'  where a quiet was taken away ({int(g.sum())}): wrong {100 * wrong_[g].mean():.1f}%, cost per 100 such nodes {100 * (cost * wrong_)[g].mean():.0f}')
# all final decisions together: which rule pays most
print('share of all nodes sampled (both trees), cost of wrong final decisions per 100 sampled nodes, old and new net:'); N_ = len(R)
for n, nm in ((1, 'reverse futility'), (4, 'stand pat over beta'), (3, 'futility'), (0, 'razoring to quiescence')): w = r == n; print(f'  {nm:24s} {100 * (cost * wrong_ * F(0, thr))[w].sum() / N_:6.1f} {100 * (cost * wrong_ * F(1, thr))[w].sum() / N_:6.1f}')
