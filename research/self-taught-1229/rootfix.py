"""rootfix.py ENGINE FENS PART PARTS OUT THRESHOLD RANDOM: root moves at 10,000 nodes by main (M), picked (P), random (R); all chosen moves and the deep move
valued by 300,000-node searches after the move. Line: i M P R deep | move:value ... (expected score of the mover)."""
import sys, subprocess, math, os
eng, fens, part, parts, out, th, rd = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5], sys.argv[6], sys.argv[7]
def eng_(*o):
    p = subprocess.Popen([eng], stdin=-1, stdout=-1, text=True); p.stdin.write('uci\nsetoption name Hash value 32\n' + ''.join(f'setoption name {a} value {b}\n' for a, b in o)); return p
def go(p, pos, n):
    p.stdin.write(f'ucinewgame\nposition fen {pos}\ngo nodes {n}\n'); p.stdin.flush(); s = 0
    while not (l := p.stdout.readline()).startswith('bestmove'):
        if not l: raise SystemExit('engine died')
        t = l.split()
        if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t: i = t.index('score'); s = int(t[i + 2]) if t[i + 1] == 'cp' else (3000 if int(t[i + 2]) > 0 else -3000)
    return l.split()[1], s
E = {'M': eng_(), 'P': eng_(('AidOn', 1), ('AidPick', 1), ('AidThreshold', th)), 'R': eng_(('AidOn', 1), ('AidPick', 2), ('AidRandom', rd))}
done = sum(1 for _ in open(out)) if os.path.exists(out) else 0
with open(out, 'a', buffering=1) as f:
    for k, (i, l) in enumerate((i, l.strip()) for i, l in enumerate(open(fens)) if i % parts == part):
        if k < done: continue
        m = [go(E[a], l, 10000)[0] for a in 'MPR'] + [go(E['M'], l, 300000)[0]]
        v = {x: 1 / (1 + math.exp(max(-3000, min(3000, go(E['M'], f'{l} moves {x}', 300000)[1])) / 173)) for x in dict.fromkeys(m)}
        f.write(f"{i} {' '.join(m)} | {' '.join(f'{x}:{y:.4f}' for x, y in v.items())}\n")
