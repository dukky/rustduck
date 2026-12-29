"""truth.py FENS OUT NODES PART PARTS: 'fen' a line -> plenty obsidian (cp, side to move; mates +-30000), fresh tables. Resumes."""
import sys, subprocess, os
out = f'{sys.argv[2]}.{sys.argv[4]}'; n, part, parts = sys.argv[3], int(sys.argv[4]), int(sys.argv[5]); E = []
done = sum(1 for _ in open(out)) if os.path.exists(out) else 0
for e in ('judges/p/plenty', 'judges/o/obsidian'):
    p = subprocess.Popen([e], stdin=-1, stdout=-1, text=True); p.stdin.write('uci\nsetoption name Hash value 8\nsetoption name Threads value 1\n'); E.append(p)
def val(p, fen):
    p.stdin.write(f'ucinewgame\nposition fen {fen}\ngo nodes {n}\n'); p.stdin.flush(); s = 'nan'
    while not (l := p.stdout.readline()).startswith('bestmove'):
        if not l: raise SystemExit('judge died')
        t = l.split()
        if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t: i = t.index('score'); s = int(t[i + 2]) if t[i + 1] == 'cp' else (30000 if int(t[i + 2]) > 0 else -30000)
    return s
with open(out, 'a', buffering=1) as f:
    k = -1
    for i, l in enumerate(open(sys.argv[1])):
        if i % parts != part: continue
        k += 1
        if k >= done: f.write(f'{i} {val(E[0], l.strip())} {val(E[1], l.strip())}\n')
