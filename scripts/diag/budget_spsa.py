"""Tune the scale values of docs/budget-search.md by games (SPSA at fixed nodes, against itself).

budget_spsa.py <engine> <state.json> <nodes> <iterations> : the state holds {"values": {name: [value, step, lo, hi]}, "fixed": "A=1 ..."};
each iteration plays 8 opening pairs between value + step and value - step. FC and BOOK name fastchess and the openings."""
import json, os, random, re, subprocess, sys
eng, path, nodes, total = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
S = json.load(open(path)); V = S['values']; S.setdefault('it', 0); S.setdefault('log', []); S.setdefault('games', 0)
PAIRS = 8
def side(name, d, sign):
    o = S['fixed'].split() + [f'{k}={round(min(max(v[0] + sign * d[k] * v[1], v[2]), v[3]))}' for k, v in V.items()]
    return ['-engine', 'cmd=' + eng, 'name=' + name] + ['option.' + x for x in o]
while S['it'] < total:
    k = S['it']; d = {n: random.choice((-1, 1)) for n in V}
    c = ['nice', os.environ['FC']] + side('up', d, 1) + side('down', d, -1) + ['-each', 'proto=uci', 'tc=inf', 'nodes=' + nodes, 'option.Hash=16', '-rounds', str(PAIRS), '-repeat',
        '-games', '2', '-concurrency', '5', '-openings', 'file=' + os.environ['BOOK'], 'format=epd', 'order=random', '-srand', str(random.randrange(1 << 30)), '-draw', 'movenumber=40',
        'movecount=8', 'score=10', '-resign', 'movecount=3', 'score=600', '-recover', '-output', 'format=fastchess']
    m = re.findall(r'Games: (\d+), Wins: (\d+), Losses: (\d+)', subprocess.run(c, capture_output=True, text=True).stdout)
    if not m or int(m[-1][0]) != 2 * PAIRS: print('bad batch', m, flush=True); S['bad'] = S.get('bad', 0) + 1; assert S['bad'] < 20; continue
    n, w, l = map(int, m[-1]); s = (w - l) / n; rate = 0.6 / (1 + 4 * k / total)
    for x, v in V.items(): v[0] = min(max(v[0] + rate * v[1] * d[x] * s, v[2]), v[3])
    S['it'] += 1; S['games'] += n
    if S['it'] % 25 == 0: S['log'].append([S['it']] + [round(v[0]) for v in V.values()]); print(S['log'][-1], flush=True)
    json.dump(S, open(path + '.new', 'w')); os.replace(path + '.new', path)
