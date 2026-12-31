"""analyse.py RUNDIR: the verdict against the bars of README.md, from the values the nets gave (pred-*.npz) and judged.npz. No card, no torch.
Gain of X over Y = 1 - squared error of X / squared error of Y, both seeds together; each net has its own scale, fitted on the other half of the positions."""
import glob, json, os, sys, numpy as np
sg = lambda x: 1 / (1 + np.exp(-np.clip(x, -40, 40)))
def scaled(v, y, w=None):
    """Expected scores from values (in units of 400): one factor a net, cross-fitted between two halves."""
    p = np.empty(len(y)); h = np.arange(len(y)) % 2 if w is None else w % 2; ks = np.exp(np.linspace(np.log(.4), np.log(8), 241))
    for a in (0, 1): e = [((sg(v[h != a] * k) - y[h != a]) ** 2).mean() for k in ks]; p[h == a] = sg(v[h == a] * ks[int(np.argmin(e))])
    return p
def load(d):
    J = np.load(os.path.join(d, 'judged.npz')); P = {}
    for f in glob.glob(os.path.join(d, 'pred-*.npz')):
        z = np.load(f); a, s = os.path.basename(f)[5:-4].rsplit('-s', 1); P[a, int(s)] = z['v']
    return J, P
def errors(J, P):
    n0 = len(J['t0']); E = {}
    for k, v in P.items(): q = v[n0:][J['node']]; E[k] = ((scaled(v[:n0], J['t0']) - J['t0']) ** 2, (scaled(q, J['t1'], J['opening']) - J['t1']) ** 2)
    return E
def gain(E, x, y, seeds, m=0, w=None, group=None, n=2000):
    a, b = [np.mean([E[k, s][m] for s in seeds], 0) for k in (x, y)]
    if w is not None: a, b = a * w, b * w
    if group is None: r = np.random.default_rng(1).poisson(1, (n, len(a))).astype(np.float32); bs = 1 - (r @ a) / (r @ b)
    else: u, i = np.unique(group, return_inverse=True); A, B = [np.bincount(i, q, len(u)) for q in (a, b)]; r = np.random.default_rng(1).poisson(1, (n, len(u))); bs = 1 - (r @ A) / (r @ B)
    return 100 * (1 - a.sum() / b.sum()), *(100 * np.percentile(bs, [2.5, 97.5]))
def verdict(g10, r2, code, look):
    """The bars. g10: r1 over r0; r2: (over r1, over mix) as (gain, low, high); code: code8 over r1; look: the control behaves."""
    if g10[0] < 8 or g10[1] < 4: return 'BROKEN: relations do not show their known gain (8% or more, lower end 4), so nothing here counts'
    if not look: return 'BROKEN: the test did not find the planted effect'
    w = min(r2, key=lambda x: x[0])
    if w[0] < 5: return 'CLOSED: piece states remove under 5% more squared error than relations alone or than the control'
    if w[0] < 10 or w[1] < 5: return 'BETWEEN: 5 to 10% (or lower end under 5): no engine work; one larger run (1/10 scale) only if code8 reaches its 7%' + (': it does' if code and code[0] >= 7 else ': it does not, so closed')
    if code is None: return 'CEILING PASSED, codes not measured'
    if code[0] < 7 or code[1] < 4: return 'CEILING PASSED, CODES FAIL: the knowledge is there but 8 states do not carry it; no engine work before another form keeps 7%'
    return 'GO: ceiling and codes both pass; next a 1/10-scale net with codes in the real trainer, then the engine'
def main(d, out=print):
    J, P = load(d); E = errors(J, P); S = sorted({s for _, s in P}); has = lambda *a: [s for s in S if all((x, s) in P for x in a)]
    out('squared error x1000 on M0 (10,000 quiet positions) and M1 (31,446 search nodes)')
    for (a, s), e in sorted(E.items()): out(f'  {a:6s} seed {s}  {1e3 * e[0].mean():7.3f}  {1e3 * e[1].mean():7.3f}')
    txt = lambda g: f'{g[0]:+6.2f}% [{g[1]:+.2f}, {g[2]:+.2f}]'; G = {}
    for x, y in (('r1', 'r0'), ('r2', 'r1'), ('mix', 'r1'), ('r2', 'mix'), ('code8', 'r1'), ('r3', 'r2'), ('r3', 'r1')):
        q = has(x, y)
        if not q: continue
        G[x, y] = gain(E, x, y, q); each = '  each seed ' + ' '.join(f'{gain(E, x, y, [s], n=2)[0]:+.2f}' for s in q) if len(q) > 1 else ''
        out(f'{x:5s} over {y:4s} M0 {txt(G[x, y])}   M1 {txt(gain(E, x, y, q, 1, group=J["opening"]))}{each}')
    if ('r2', 'r1') in G and ('code8', 'r1') in G: out(f'share of the ceiling the 8 codes keep: {100 * G["code8", "r1"][0] / G["r2", "r1"][0]:.0f}%')
    for m, name, K, idx in ((1, 'M1', J['k1'], J['node']), (0, 'M0', J['k0'], None)):
        q = has('r1', 'r2', 'mix')
        if not q: break
        out(f'where the gain sits, {name}: share of positions; gain of r2 over r1, of r2 over mix' + (', of code8 over r1' if has('code8', 'r1') else ''))
        W = {str(n): K[:, i] for i, n in enumerate(J['kinds'])}; W = {'any guard in trouble': K[:, :3].any(1), **W}
        for n, w in W.items():
            w = w if idx is None else w[idx]; g = J['opening'] if m else None
            if w.sum() < 50: continue
            out(f'  {n:22s} {100 * w.mean():5.1f}%  {txt(gain(E, "r2", "r1", q, m, w, g))}  {txt(gain(E, "r2", "mix", q, m, w, g))}' + (f'  {txt(gain(E, "code8", "r1", has("code8", "r1"), m, w, g))}' if has('code8', 'r1') else ''))
    pl = os.path.join(d, 'plant.json'); look = json.load(open(pl))['ok'] if os.path.exists(pl) else None
    out('planted effect: ' + ('not run' if look is None else 'found' if look else 'NOT FOUND'))
    ch = os.path.join(d, 'churn.json')
    if os.path.exists(ch) and ('code8', 'r1') in G:
        c = json.load(open(ch)); t = .06 + .048 * c['rows']; e = 4.4 * G['code8', 'r1'][0]; p = 76 * np.log2(1 + t)
        out(f'codes: {c["rows"]:.2f} rows changed a move and perspective beyond the pieces\' own (relations {c["rels"]:.2f}), {c["used"]:.1f} of 8 states in use; time a node about +{100 * t:.0f}% (guess), {-p:.0f} Elo; gain at equal nodes about {e:+.0f}; net {e - p:+.0f}, give or take 20')
    if ('r1', 'r0') in G and ('r2', 'r1') in G and ('r2', 'mix') in G:
        f = min(1, 15 / max(G['r1', 'r0'][0], 1e-9)); out(f'for the Elo guess: relations gain {G["r1", "r0"][0]:.1f}% here and 15% in 1/10-scale nets, so a gain here may shrink to {100 * f:.0f}% of itself: r2 {f * G["r2", "r1"][0]:+.1f}%, about {4.4 * f * G["r2", "r1"][0]:+.0f} Elo at equal nodes')
        v = verdict(G['r1', 'r0'], [G['r2', 'r1'], G['r2', 'mix']], G.get(('code8', 'r1')), look is not False); out('VERDICT ' + v + f' (seeds: {len(has("r1", "r2", "mix"))})'); return G, v
    out('VERDICT none: arms are missing'); return G, None
if __name__ == '__main__': main(sys.argv[1])
