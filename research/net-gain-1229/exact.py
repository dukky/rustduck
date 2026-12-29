"""exact.py A 'uses' B FENS N: do two builds search move by move and node by node the same? Hash and histories are carried over
from position to position as in a game (new game every 20). Compares every info line (depth, score, nodes, pv) without times."""
import subprocess, sys, re
a, uses, b, fens, n = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], int(sys.argv[5])
def start(e, u):
    p = subprocess.Popen([e], stdin=-1, stdout=-1, text=True, bufsize=1 << 16)
    p.stdin.write('setoption name Hash value 16\n' + (f'setoption name Uses value {u}\n' if u else '')); return p
def go(p, cmds):
    p.stdin.write(cmds); p.stdin.flush(); out = []
    while True:
        l = p.stdout.readline()
        if not l: raise SystemExit('engine died')
        if l.startswith('info string'): continue
        out.append(re.sub(r' (time|nps|hashfull) \d+', '', l.strip()))
        if l.startswith('bestmove'): return out
P, Q = start(a, uses), start(b, None); bad = lines = 0
F = [l.split(';')[0].strip() for l in open(fens)][:n * 97:97]
for i, f in enumerate(F):
    f = ' '.join(f.split()[:4]) + ' 0 1'; mv = []
    for ply in range(10):
        c = ('ucinewgame\n' if i % 20 == 0 and ply == 0 else '') + f'position fen {f}' + (' moves ' + ' '.join(mv) if mv else '') + '\ngo nodes 100000\n'
        x, y = go(P, c), go(Q, c); lines += len(x)
        if x != y: bad += 1; print('DIFFERENT', f, mv, [p for p in zip(x, y) if p[0] != p[1]][:1])
        m = y[-1].split()[1]
        if m in ('(none)', '0000'): break
        mv.append(m)
print(f'{uses or "-"} {a} against {b}: {lines} lines of output, {bad} searches differ')
