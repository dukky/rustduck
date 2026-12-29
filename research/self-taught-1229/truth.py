"""truth.py FENS OUT NODES PART PARTS: 'fen' a line -> two outside judges (cp, side to move; mates +-30000), fresh tables. Resumes.
A search over 60 s (they take under 2) counts as stuck: its judge is ended and started again, the position gets nan."""
import sys, subprocess, os, threading
out = f'{sys.argv[2]}.{sys.argv[4]}'; n, part, parts = sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
def start(e):
    p = subprocess.Popen([e], stdin=-1, stdout=-1, text=True); p.stdin.write('uci\nsetoption name Hash value 8\nsetoption name Threads value 1\n'); return p
J = ['judges/p/plenty', 'judges/o/obsidian']; E = [start(e) for e in J]
def val(k, fen):
    p = E[k]; t = threading.Timer(60, p.kill); t.start(); s = 'nan'
    try:
        p.stdin.write(f'ucinewgame\nposition fen {fen}\ngo nodes {n}\n'); p.stdin.flush()
        while not (l := p.stdout.readline()).startswith('bestmove'):
            if not l: p.wait(); E[k] = start(J[k]); return 'nan'
            t_ = l.split()
            if 'score' in t_ and 'lowerbound' not in t_ and 'upperbound' not in t_: i = t_.index('score'); s = int(t_[i + 2]) if t_[i + 1] == 'cp' else (30000 if int(t_[i + 2]) > 0 else -30000)
    finally: t.cancel()
    return s
done = sum(1 for _ in open(out)) if os.path.exists(out) else 0
with open(out, 'a', buffering=1) as f:
    k = -1
    for i, l in enumerate(open(sys.argv[1])):
        if i % parts != part: continue
        k += 1
        if k >= done: f.write(f'{i} {val(0, l.strip())} {val(1, l.strip())}\n')
for p in E: p.kill()
