"""classes.py: depth / search did not look / value wrong, by loss; chance repair as control; writes misjudged.tsv (id, class, side judged wrongly, fen after the move, ours, judges')."""
from load import *
J = {i: {x: es(q) for x, q in r['j'].items()} for i, r in S2.items()}; big = [i for i in ids if i in S2 and S2[i]['big']]; T = {}; out = open('misjudged.tsv', 'w'); C = {}
for i in big:
    r = S2[i]; z = J[i]; b, mv = r['b'], r['m']; L = z[b] - z[mv]; best = max(z.values()); l = lambda k: best - z[r[k][1]]; rep = {k: l(k) <= (best - z[mv]) / 2 for k in ('noise', 'm1', 'm4')}
    c = {x: q[0] for x, q in r['c'].items()}; m4 = r['m4'][1]
    if best - z[mv] < .01: k = 'judges take it back'
    elif rep['m4']: k = 'c depth'
    elif c[b] > c[m4] + 0: k = 'b not looked at'
    else: k = 'a value wrong'
    C[i] = (k, L, rep); o = {x: float(sg(c[x] / K)) - z[x] for x in (b, m4) if x in c}; x = max(o, key=lambda q: abs(o[q])); bd = chess.Board(POS[i][9]); bd.push_uci(x)
    out.write(f"{i}\t{k}\t{'ours too high' if x == m4 else 'better move too low'}\t{L:.4f}\t{o[x]:.4f}\t{x}\t{bd.fen()}\n")
A = [i for i in ids if i in S2]; W = {i: w[idx[i]] for i in A}; tot = sum(w[idx[i]] * loss[idx[i]] for i in A); bt = sum(W[i] * C[i][1] for i in big)
print(len(ids), 'turns', len(big), 'mistakes; loss a turn %.3f hundredths; the mistakes hold %.0f%% (the rest: small differences)' % (100 * tot / w.sum(), 100 * bt / tot))
g = np.random.default_rng(3); O = {i: opi[idx[i]] for i in big}; u = np.unique(opi)
def sh(f):
    v = np.bincount([O[i] for i in big], [W[i] * C[i][1] * f(C[i]) for i in big], len(u)); t = np.bincount([O[i] for i in big], [W[i] * C[i][1] for i in big], len(u)); q = g.multinomial(len(u), np.ones(len(u)) / len(u), 2000); return 100 * v.sum() / t.sum(), *np.percentile(100 * (q @ v) / (q @ t), [2.5, 97.5])
for k in ('c depth', 'b not looked at', 'a value wrong', 'judges take it back'): print(f'{k:22s} n {sum(C[i][0] == k for i in big):4d}  share of the mistakes\' loss %.1f [%.1f, %.1f]' % sh(lambda c: c[0] == k))
for k in ('noise', 'm1', 'm4'): print(f'halved or better by {k:6s} %.1f [%.1f, %.1f]' % sh(lambda c: c[2][k]))
print('  by material: ' + '; '.join(f'{a}-{b}: ' + ' '.join(f"{k[0]} {100 * sum(W[i] * C[i][1] for i in big if C[i][0] == k and a <= npm[idx[i]] < b) / bt:.0f}" for k in ('c depth', 'b not looked at', 'a value wrong')) for a, b in ((0, 20), (20, 36), (36, 50), (50, 80))))
