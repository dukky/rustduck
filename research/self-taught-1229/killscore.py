"""killscore.py DIR: the arms against main, 95% by opening; P minus R on the same openings; counts. DIR holds ARM-CHUNK.pgn/.ok/.cnt of all servers (a chunk played twice counts once)."""
import sys, re, glob, math, os, random
d = sys.argv[1]; S = {}; C = {}; bad = 0
elo = lambda x: -400 * math.log10(1 / min(max(x, .002), .998) - 1)
for f in sorted(glob.glob(f'{d}/**/*.ok', recursive=True)):
    b = f[:-3]; arm, c = os.path.basename(b).rsplit('-', 1); c = int(c); r = {}
    if arm in S and any(k[0] == c for k in S[arm]): continue
    for g in open(b + '.pgn').read().split('[Event ')[1:]:
        h = dict(re.findall(r'\[(\w+) "(.*?)"\]', g)); s = {'1-0': 1, '0-1': 0, '1/2-1/2': .5}[h['Result']]
        bad += h.get('Termination', 'normal') not in ('normal', 'adjudication'); r.setdefault(h['FEN'], []).append(s if h['White'] == 'cand' else 1 - s)
    for k, v in r.items():
        assert len(v) == 2, (b, k); S.setdefault(arm, {})[c, k] = sum(v) / 2
    if os.path.exists(b + '.cnt'):
        for l in open(b + '.cnt'): C[arm] = [x + int(y) for x, y in zip(C.get(arm, [0] * 9), l.split() + [1])]
def ci(v, f, n=4000):
    rng = random.Random(1); m = sorted(f([v[rng.randrange(len(v))] for _ in v]) for _ in range(n)); return m[int(.025 * n)], m[int(.975 * n)]
mean = lambda v: sum(v) / len(v)
for a in ('P', 'R', 'S', 'plant'):
    if a in S: v = list(S[a].values()); lo, hi = ci(v, lambda x: elo(mean(x))); print(f'{a:6s} {2 * len(v):5d} games {elo(mean(v)):+6.1f} [{lo:+.1f}, {hi:+.1f}]')
if 'P' in S and 'R' in S:
    k = [x for x in S['P'] if x in S['R']]; v = [(S['P'][x], S['R'][x]) for x in k]; f = lambda x: elo(mean([a for a, _ in x])) - elo(mean([b for _, b in x])); lo, hi = ci(v, f)
    print(f'P - R  {len(k)} openings {f(v):+.1f} [{lo:+.1f}, {hi:+.1f}]')
print('irregular endings', bad, '\ncounts: corrected share of asked places | of different places | free searches a move | static values asked per node | mean shift, cp')
for a, x in C.items(): print(f'{a:6s} {100 * x[3] / x[1]:.2f}% | {100 * x[6] / x[5]:.2f}% | {x[4] / x[8]:.0f} | {x[1] / x[0]:.2f} | {x[7] / max(1, x[3]):.1f}   ({x[8]} moves)')
