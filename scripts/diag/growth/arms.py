"""arms.py out proc procs seconds [limit]: every arm on every position, position by position, until time is up."""
import json, os, re, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from uci import E, its
ARMS = {'main': {}, 'memo1': {'NullMemo': 1}, 'memo2': {'NullMemo': 2}, 'rc30': {'RandCut': 30}, 'rc60': {'RandCut': 60},
        'nonull': {'RandNull': 1024}, 'noprobcut': {'ProbcutMinDepth': 99}, 'nose': {'SeMinDepth': 99}}
OFF = {'NullMemo': 0, 'RandCut': 0, 'RandNull': 0, 'ProbcutMinDepth': 5, 'SeMinDepth': 7}
out, k, n, secs = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), float(sys.argv[4])
lim = sys.argv[5] if len(sys.argv) > 5 else 'depth 17'
t0 = time.time()
e = E('./target/release/rustduck', 64)
pos = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'positions.txt')).read().split('\n')
with open(out, 'w') as f:
    for i in range(k, len(pos) - 1, n):
        if time.time() - t0 > secs:
            break
        row = {'i': i, 'fen': pos[i]}
        for a, o in ARMS.items():
            for x, v in {**OFF, **o}.items():
                e.w(f'setoption name {x} value {v}')
            r = e.go(pos[i], lim)
            row[a] = {'nodes': its(r), 'best': r[-1].split()[1]}
        f.write(json.dumps(row) + '\n')
        f.flush()
e.close()
