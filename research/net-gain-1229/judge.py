"""judge.py POSITIONS ARMSDIR OUT PART PARTS: value of every move some arm chose, where arms differ, by the search after it. Line: id move plenty obsidian old new (mover's cp; mates +-30000). Resumes."""
import sys, subprocess, os, glob
P = {l.split(';')[0]: l.rstrip('\n').split(';') for l in open(sys.argv[1])}; part, parts = int(sys.argv[4]), int(sys.argv[5]); C = {}
for f in sorted(glob.glob(sys.argv[2] + '/*.txt')):
    if os.path.exists(f[:-4] + '.done'):
        for l in open(f): i, m, _ = l.split(); C.setdefault(i, set()).add(m)
out = f'{sys.argv[3]}{part}.txt'; done = {tuple(l.split()[:2]) for l in open(out)} if os.path.exists(out) else set()
J = [('judges/p/plenty', 1000000), ('judges/o/obsidian', 1000000), ('./old-bin', 500000), ('./new-bin', 500000)]; E = []
for e, n in J:
    p = subprocess.Popen([e], stdin=-1, stdout=-1, text=True); p.stdin.write('uci\nsetoption name Hash value 32\nsetoption name Threads value 1\n'); E.append((p, n))
def val(p, n, pos):
    p.stdin.write(f'ucinewgame\n{pos}\ngo nodes {n}\n'); p.stdin.flush(); s = None
    while not (l := p.stdout.readline()).startswith('bestmove'):
        if not l: raise SystemExit('judge died')
        t = l.split()
        if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t: i = t.index('score'); s = int(t[i + 2]) if t[i + 1] == 'cp' else (30000 if int(t[i + 2]) > 0 else -30000)
    return s
with open(out, 'a', buffering=1) as f:
    for k, (i, ms) in enumerate(C.items()):
        if k % parts != part or len(ms) < 2: continue
        q = P[i]
        for m in sorted(ms):
            if (i, m) in done: continue
            v = [val(p, n, f'position fen {q[4]} moves {q[5]} {m}'.replace('  ', ' ')) for p, n in E]
            f.write(f'{i} {m} ' + ' '.join(str(-x) if x is not None else 'nan' for x in v) + '\n')
