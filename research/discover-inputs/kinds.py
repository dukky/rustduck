"""kinds.py CTRL.bin|PAIR.bin...: families' sums, and for a man with an empty square the groups (man, step, who attacks the square). rate = cases a side and position."""
import sys, struct
from groups import *
ST = ['own only', 'theirs only', 'both', 'nobody']; CTRL = 3 * start[-1]
def ctrl(path):
    G = defaultdict(lambda: [0.0, 0.0, 0.0])
    for i, n, e, a, b, ab, cases, _ in read(path):
        m, r = divmod(i - CTRL, 256); s, st = divmod(r, 4)
        g = (m // 384, m // 64 % 6, abs(s % 8 - m % 8), s // 8 - m % 64 // 8, st); v = G[g]; v[0] += 2 * ab / e / cases; v[1] += n / cases; v[2] += 1
    return G
def reach(g):
    return hits(g[0], g[1], g[2], g[3])
if __name__ == '__main__':
    for p in sys.argv[1:]:
        if 'ctrl' in p:
            G = ctrl(p); print('==', p, 'sum %.3e' % sum(v[0] for v in G.values()), 'groups', len(G))
            for st in range(4):
                for near in (0, 1):
                    x = [v for g, v in G.items() if g[4] == st and (max(g[2], abs(g[3])) <= 1) == bool(near)]; print(f'  {ST[st]:12} {"next to the man" if near else "further":16} gain {sum(v[0] for v in x):.3e} rate {sum(v[1] for v in x):.1f}')
            for k in range(12):
                x = [(g, v) for g, v in G.items() if g[0] * 6 + g[1] == k]; print(f'  {"own" if k < 6 else "their"} {K[k % 6]}: {sum(v[0] for _, v in x):.3e}', end='')
            print()
            for g, v in sorted(G.items(), key=lambda x: -x[1][0])[:22]: print(f'   {v[0]:.2e} rate {v[1]:.3f} {"own" if g[0] == 0 else "their"} {K[g[1]]}, empty square {g[2]},{g[3]:+d}, attacked by {ST[g[4]]}{" (he reaches it)" if reach(g) else ""}')
        else:
            G, t = groups(p); print('==', p, 'sum %.3e' % t); F = defaultdict(float)
            for g, v in G.items(): F[label(g)] += v[0]
            print('  ', {k: '%.2e' % v for k, v in F.items()})
            for g in sorted((g for g in G if G[g][1] >= 5000), key=lambda g: -G[g][0])[:16]: print(f'   {G[g][0]:.2e} {name(g)} [{label(g)}]')
