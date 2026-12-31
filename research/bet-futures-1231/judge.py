"""judge.py NAME PART PARTS NODES: both outside engines, NODES after each child of NAME.fen, fresh tables. NAME.jPART: row, two scores (child's side to move). Resumes."""
import subprocess, sys, os
name, part, parts, nodes = sys.argv[1], *map(int, sys.argv[2:5])
E = []
for b in ('judges/p/plenty', 'judges/o/obsidian'):
    p = subprocess.Popen([b], stdin=-1, stdout=-1, text=True, bufsize=1); p.stdin.write('uci\nsetoption name Hash value 16\nsetoption name Threads value 1\nisready\n'); E.append(p)
def val(p, fen):
    p.stdin.write(f'ucinewgame\nposition fen {fen}\ngo nodes {nodes}\n'); c = None
    while not (l := p.stdout.readline()).startswith('bestmove'):
        if not l: raise SystemExit('engine died at ' + fen)
        t = l.split()
        if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
            i = t.index('score'); v = int(t[i + 2]); c = v if t[i + 1] == 'cp' else (30000 if v > 0 else -30000)
    return c
out = f'{name}.j{part}'; have = {int(l.split()[0]) for l in open(out)} if os.path.exists(out) else set()
with open(out, 'a', buffering=1) as f:
    for i, l in enumerate(open(name + '.fen')):
        if i // 2 % parts != part or i in have: continue
        fen = l.rstrip('\n').split('\t')[2]
        v = [val(p, fen) for p in E]
        if None in v:  # no legal move: mated or stalemate
            v = [None, None]
        f.write(f'{i} {v[0]} {v[1]}\n')
for p in E: p.stdin.write('quit\n'); p.stdin.close(); p.wait()
