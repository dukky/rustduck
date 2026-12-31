"""ntd.py PART PARTS OUT CONFIG...: nodes to depth 13, four turns a game; CONFIG = name:ARM:T (ARM as in `hist arms`), or main."""
import subprocess, sys
part, parts, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
p = subprocess.Popen(['./hs/target/release/rustduck'], stdin=-1, stdout=-1, text=True); p.stdin.write('setoption name Hash value 16\n')
with open(f'{out}.{part}', 'w') as h:
    for l in open('live.txt'):
        i, ply, fen, mv = l.rstrip('\n').split(';'); ply = int(ply); mv = mv.split()
        if int(i) % parts != part: continue
        for c in sys.argv[4:]:
            p.stdin.write('hist off\nucinewgame\n' if c == 'main' else 'hist arms %s\nhist live 0 %s\nucinewgame\n' % tuple(c.split(':')[1:])); N = []
            for t in range(4):
                p.stdin.write(f'position fen {fen} moves {" ".join(mv[:ply + 2 * t])}\ngo depth 13\n'); p.stdin.flush(); n = 1
                while not (x := p.stdout.readline()).startswith('bestmove'):
                    if not x: raise SystemExit('died')
                    w = x.split()
                    if 'nodes' in w: n = int(w[w.index('nodes') + 1])
                N.append(n)
            h.write(f'{i} {c.split(":")[0]} {" ".join(map(str, N))}\n'); h.flush()
