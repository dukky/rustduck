"""analyse.py RUNDIR: the verdict against the bars of README.md, from the values the nets gave (pred-*.npz) and judged.npz. No card, no torch.
Three measures: M0 = squared error on 10,000 quiet judged positions (the bars); V = validation loss on the training target (must agree in sign); M1 = 31,446 search nodes (breakdown only).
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
        z = np.load(f); a, s = os.path.basename(f)[5:-4].rsplit('-s', 1); P[a, int(s)] = z['v'], z['e']
    return J, P
def errors(J, P):
    n0 = len(J['t0']); E = {}
    for k, (v, e) in P.items(): q = v[n0:][J['node']]; E[k] = ((scaled(v[:n0], J['t0']) - J['t0']) ** 2, (scaled(q, J['t1'], J['opening']) - J['t1']) ** 2, e.astype(np.float64))
    return E
def gain(E, x, y, seeds, m=0, w=None, group=None, n=2000):
    if m == 2 and group is None: group = np.arange(len(E[x, seeds[0]][2])) // 200      # 4,500 blocks of neighbours: a bootstrap over 900,000 would not fit
    a, b = [np.mean([E[k, s][m] for s in seeds], 0) for k in (x, y)]
    if w is not None: a, b = a * w, b * w
    if group is None: r = np.random.default_rng(1).poisson(1, (n, len(a))).astype(np.float32); bs = 1 - (r @ a) / (r @ b)
    else: u, i = np.unique(group, return_inverse=True); A, B = [np.bincount(i, q, len(u)) for q in (a, b)]; r = np.random.default_rng(1).poisson(1, (n, len(u))); bs = 1 - (r @ A) / (r @ B)
    return 100 * (1 - a.sum() / b.sum()), *(100 * np.percentile(bs, [2.5, 97.5]))
def curves(d):
    """M0 errors at a quarter, half, three quarters and the end, for each seed that has them."""
    C = {}
    for f in glob.glob(os.path.join(d, 'curve-*.json')):
        for i, (_, e) in enumerate(json.load(open(f))[-4:]):
            for k, v in e.items(): C.setdefault(int(f[:-5].rsplit('-s', 1)[1]), {}).setdefault(k, []).append(v)
    return list(C.values())
def growing(C, x):
    """Whether the gain of x over the better of r1 and mix still grows: above 0 at the end, larger at each of the last two marks, and by 1.5 points or more since half way (seeds averaged)."""
    C = [c for c in C if all(len(c.get(k, ())) == 4 for k in (x, 'r1', 'mix'))]
    if not C: return False
    m = {k: np.mean([c[k] for c in C], 0) for k in (x, 'r1', 'mix')}; g = 100 * (1 - m[x] / np.minimum(m['r1'], m['mix'])); return bool(g[3] > 0 and g[3] > g[2] > g[1] and g[3] - g[1] >= 1.5)
def verdict(g10, c, small, code, look, vc, vs, vk, up_=(), n=(2, 2, 2)):
    """The bars. Gains as (gain, low, high) in percent. g10: r1 over r0; c: r2 over r1 and over mix; small: over r1 and over mix; code: code8 over r1; look: the planted effect was found;
    vc, vs, vk: the same comparisons (small and code8 over r1) in validation loss, which must lie above zero with their lower ends; up_: arms whose gain still grows; n: seeds of r2, small, code8.
    One seed can close only if an upper end is under 5% too, and can never say GO."""
    if g10[0] < 8 or g10[1] < 4: return 'BROKEN: relations do not show their known gain (8% or more, lower end 4), so nothing here counts'
    w = min(c, key=lambda x: x[0]); up = lambda x: x is not None and x[1] > 0; two = n[0] > 1
    s = small is not None and small[0][0] >= 7 and small[0][1] >= 4 and small[1][0] >= 5 and up(vs); k = code is not None and code[0] >= 7 and code[1] >= 4 and up(vk)
    under = w[0] < 5 if two else min(x[2] for x in c) < 5
    if under and up_: return 'STILL GROWING: under the bar, but the gain of ' + ' and '.join(up_) + ' was still growing at the end: second night, twice as long'
    if not look and (under or two and (w[0] < 10 or w[1] < 5)): return 'NO VERDICT: no clear gain, but the planted effect was not found either, so the test may be blind to such a gain'
    if under: return 'CLOSED: piece states remove under 5% more squared error than relations alone or than the control' + ('' if two else ', upper end included') + (' (BUT small reaches its own bar, so r2 was no ceiling: look again before closing)' if s else '')
    if not two: return f'SECOND NIGHT: one seed decides nothing here; the lesser gain of r2 is {w[0]:+.1f}% [{w[1]:+.1f}, {w[2]:+.1f}] (bar 10, closed under 5)' + ''.join(f', {x} reaches its bar' for x, y in (('small', s), ('code8', k)) if y)
    if not all(up(x) for x in vc): return 'YARDSTICKS DISAGREE: closer to the judges, not better on the training target; no step without a look at why'
    if w[0] < 10 or w[1] < 5: return 'BETWEEN: 5 to 10% (or lower end under 5): only the play test of README.md' + (', with ' + ' and '.join(x for x, y in (('small', s), ('code8', k)) if y) if s or k else ', and only for r2 against r1: no buildable arm reaches its bar')
    if s and n[1] > 1 or k and n[2] > 1: return 'GO: ' + ', '.join(x for x, y in (('small', s and n[1] > 1), ('code8', k and n[2] > 1)) if y) + '; next the play test of README.md'
    if small is None or code is None or min(n) < 2: return 'CEILING PASSED, buildable arms not all measured with two seeds: second night'
    return 'CEILING PASSED, NEITHER BUILDABLE ARM: the knowledge is there but neither form carries it; no engine work'
def main(d, out=print):
    J, P = load(d); E = errors(J, P); S = sorted({s for _, s in P}); has = lambda *a: [s for s in S if all((x, s) in P for x in a)]
    out('squared error x1000 on M0 (10,000 quiet positions) and M1 (31,446 search nodes); V, validation loss on the training target')
    for (a, s), e in sorted(E.items()): out(f'  {a:6s} seed {s}  {1e3 * e[0].mean():7.3f}  {1e3 * e[1].mean():7.3f}  {1e3 * e[2].mean():8.4f}')
    txt = lambda g: f'{g[0]:+6.2f}% [{g[1]:+.2f}, {g[2]:+.2f}]'; G = {}; V = {}
    for x, y in (('r1', 'r0'), ('r2', 'r1'), ('mix', 'r1'), ('r2', 'mix'), ('small', 'r1'), ('small', 'mix'), ('code8', 'r1'), ('code8', 'mix'), ('r3', 'r2')):
        q = has(x, y)
        if not q: continue
        G[x, y] = gain(E, x, y, q); V[x, y] = gain(E, x, y, q, 2); each = '  each seed ' + ' '.join(f'{gain(E, x, y, [s], n=2)[0]:+.2f}' for s in q) if len(q) > 1 else ''
        out(f'{x:5s} over {y:4s} M0 {txt(G[x, y])}   V {txt(V[x, y])}   M1 {txt(gain(E, x, y, q, 1, group=J["opening"]))}{each}')
    if ('r1', 'r0') in G:
        u = lambda k: f'{G[k][0] / G["r1", "r0"][0]:+.2f} by M0, {V[k][0] / V["r1", "r0"][0]:+.2f} by V'
        out('in units of what relations gain over pieces alone here (at 1/10 scale that step was +80 Elo at equal nodes): ' + '; '.join(f'{x} over {y} {u((x, y))}' for x, y in G if y == 'r1'))
    for m, name, K, idx in ((1, 'M1', J['k1'], J['node']), (0, 'M0', J['k0'], None)):
        q = has('r1', 'r2', 'mix')
        if not q: break
        out(f'where the gain sits, {name}: share of positions; gain of r2 over r1, of r2 over mix' + ''.join(f', of {k} over r1' for k in ('small', 'code8') if has(k, 'r1')))
        W = {str(n): K[:, i] for i, n in enumerate(J['kinds'])}; W = {'any guard in trouble': K[:, :3].any(1), **W}
        for n, w in W.items():
            w = w if idx is None else w[idx]; g = J['opening'] if m else None
            if w.sum() < 50: continue
            out(f'  {n:22s} {100 * w.mean():5.1f}%  {txt(gain(E, "r2", "r1", q, m, w, g))}  {txt(gain(E, "r2", "mix", q, m, w, g))}' + ''.join(f'  {txt(gain(E, k, "r1", has(k, "r1"), m, w, g))}' for k in ('small', 'code8') if has(k, 'r1')))
    pl = os.path.join(d, 'plant.json'); look = json.load(open(pl))['ok'] if os.path.exists(pl) else None
    out('planted effect: ' + ('not run' if look is None else 'found' if look else 'NOT FOUND'))
    ch = os.path.join(d, 'churn.json')
    if os.path.exists(ch):
        c = json.load(open(ch)); out(f'a move, for each view: {c["rels"]:.2f} relations change, {c["touched"]:.2f} pieces are touched' + (f', {c["rows"]:.2f} code rows change beyond the pieces\' own; {c["used"]:.1f} of 8 states in use' if 'rows' in c else ''))
    if all(k in G for k in (('r1', 'r0'), ('r2', 'r1'), ('r2', 'mix'))):
        g = G.get; v = verdict(G['r1', 'r0'], [G['r2', 'r1'], G['r2', 'mix']], (G['small', 'r1'], G['small', 'mix']) if ('small', 'r1') in G and ('small', 'mix') in G else None, g(('code8', 'r1')), look, [V['r2', 'r1'], V['r2', 'mix']], V.get(('small', 'r1')), V.get(('code8', 'r1')), [x for x in ('r2', 'small') if growing(curves(d), x)], tuple(len(has('r1', 'mix', x)) for x in ('r2', 'small', 'code8')))
        out('VERDICT ' + v + f' (seeds: {len(has("r1", "r2", "mix"))})'); return G, v
    out('VERDICT none: arms are missing'); return G, None
if __name__ == '__main__': main(sys.argv[1])
