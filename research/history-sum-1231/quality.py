"""quality.py PART PARTS OUT CONFIG...: bar 3. Moves at 25,000 nodes (fresh tables) by main and each CONFIG (name:ARM:T) at up to 16 positions of each live game; differing moves valued by an outside engine, 300,000 nodes after the move."""
import subprocess, sys, math
part, parts, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
E = subprocess.Popen(['./hs/target/release/rustduck'], stdin=-1, stdout=-1, text=True); J = subprocess.Popen(['../netgain/judges/p/plenty'], stdin=-1, stdout=-1, text=True)
E.stdin.write('setoption name Hash value 16\n'); J.stdin.write('uci\nsetoption name Hash value 16\nsetoption name Threads value 1\n')
def go(p, t):
    p.stdin.write(t); p.stdin.flush(); c = 0
    while not (l := p.stdout.readline()).startswith('bestmove'):
        if not l: raise SystemExit('died')
        w = l.split()
        if 'score' in w and 'lowerbound' not in w and 'upperbound' not in w: i = w.index('score'); c = int(w[i + 2]) if w[i + 1] == 'cp' else math.copysign(3000, int(w[i + 2]))
    return l.split()[1], c
with open(f'{out}.{part}', 'w') as h:
    for l in open('live.txt'):
        i, ply, fen, mv = l.rstrip('\n').split(';'); mv = mv.split()
        if int(i) % parts != part: continue
        n = len(mv); st = max(1, n // 16)
        for q in range(2, n + 1, st):
            pos = f'position fen {fen} moves {" ".join(mv[:q])}'; M = []
            for c in ['main'] + sys.argv[4:]:
                M.append(go(E, ('hist off\nucinewgame\n' if c == 'main' else 'hist arms %s\nhist live 0 %s\nucinewgame\n' % tuple(c.split(':')[1:])) + pos + '\ngo nodes 25000\n')[0])
            v = {m: 1 / (1 + math.exp(go(J, f'ucinewgame\n{pos} {m}\ngo nodes 300000\n')[1] / 82)) for m in set(M)} if len(set(M)) > 1 else {M[0]: 0}
            h.write(f'{i} {q} ' + ' '.join(f'{100 * (v[m] - v[M[0]]):.2f}' for m in M[1:]) + '\n'); h.flush()
