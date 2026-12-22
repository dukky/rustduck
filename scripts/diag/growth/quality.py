"""quality.py out proc procs seconds limit judge_nodes: main, memo2 and a random cut of the same size on fresh
positions; where root moves differ, Stockfish 19 (black box) scores each move with searchmoves."""
import json, os, re, sys, time
D = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, D)
from uci import E, its
ARMS = {'main': {}, 'memo2': {'NullMemo': 2}, 'rc30': {'RandCut': 30}}
OFF = {'NullMemo': 0, 'RandCut': 0}
out, k, n, secs, lim, jn = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), float(sys.argv[4]), sys.argv[5], sys.argv[6]
t0 = time.time()
e = E('./target/release/rustduck', 64)
s = E('./sf', 64, [('UCI_ShowWDL', 'true')])
pos = open(os.path.join(D, 'positions2.txt')).read().split('\n')
with open(out, 'w') as f:
    for i in range(k, len(pos) - 1, n):
        if time.time() - t0 > secs:
            break
        row = {'i': i, 'nodes': {}, 'mv': {}, 'sc': {}}
        for a, o in ARMS.items():
            for x, v in {**OFF, **o}.items():
                e.w(f'setoption name {x} value {v}')
            r = e.go(pos[i], lim)
            row['mv'][a] = r[-1].split()[1]
            row['nodes'][a] = max(its(r).values())
        mv = sorted(set(row['mv'].values()))
        if len(mv) > 1:
            for m in mv:
                l = [x for x in s.go(pos[i], f'nodes {jn} searchmoves {m}') if ' wdl ' in x][-1]
                w = re.search(r'wdl (\d+) (\d+) (\d+)', l)
                c = re.search(r'score (cp|mate) (-?\d+)', l)
                row['sc'][m] = [(int(w[1]) + int(w[2]) / 2) / 1000, int(c[2]) if c[1] == 'cp' else (3000 if int(c[2]) > 0 else -3000)]
        f.write(json.dumps(row) + '\n')
        f.flush()
e.close()
s.close()
