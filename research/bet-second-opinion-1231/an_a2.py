"""an_a2.py: part A at equal total cost, from the logs. Policy 'known signals' and policy 'known signals + observer' spend the same mean number of main nodes B, the observer's included; and main alone at B."""
import sys; sys.argv = ['an.py']
import an, numpy as np
from an import K, P, at, T, V, best, ci, cv, d, f3, ids, mv, n, obs, rd, top, traj, CP
price = {'rd11': 25 * .8, 'rd11-100': 100 * .8, 'rel512c': 25 * 2.7, 'rel512c-100': 100 * 2.7, 'lc0kb64': 25 * 1.23, 'lc0kb64-100': 100 * 1.23, 'own60kb64': 25 * 1.23, 'wide': 25 * 1.6, 'mcts': 100, 'careful': 25, 'hce': 12, 'noise': 25}
raw = {'rel512c': 25, 'rel512c-100': 100, 'lc0kb64': 25, 'lc0kb64-100': 100, 'mcts': 25}
pk = cv(K); O = {o: rd(o) for o in price if o not in ('rd11', 'rd11-100')}; O['rd11'] = P['rd11.25000']; O['rd11-100'] = P['rd11.100000']; O['PLANT stockfish'] = P['stockfish-19.25000']; O['PLANT gaia'] = P['gaia-4.5.2.25000']; price.update({'PLANT stockfish': 50, 'PLANT gaia': 50}); raw.update({'PLANT stockfish': 25, 'PLANT gaia': 25})
la = traj - traj[:, [2]]; la = np.where(np.isnan(la), 0, la)
for B in (200, 300, 400):
    q = (B - 100) / 400; b = top(pk, q); o = la[:, CP.index(B * 1000)] if B * 1000 in CP else None
    print(f'\nB = {B}k: known signals over main at 100k {f3(ci(d * b))}', '' if o is None else f'; known signals over main alone at B {f3(ci(d * b - o))}')
    for o_, A in O.items():
        pf = cv(np.hstack([K, obs(A)])); r = []
        for c in (price[o_], raw.get(o_)):
            if c is None: r.append(''); continue
            qq = (B - 100 - c) / 400; r.append('cannot pay' if qq < 0 else f3(ci(d * (top(pf, qq) - b))))
        print(f'  {o_}: observer against known signals, measured price ({price[o_]:.0f}k) {r[0]}; kind price {r[1]}', flush=True)
