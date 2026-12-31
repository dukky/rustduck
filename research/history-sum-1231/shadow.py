"""shadow.py SET PART PARTS SAMPLE OUT ARMS...: searches of 100,000 nodes, four turns a game; OUT.PART gets the records of each game after 'G line'."""
import subprocess, sys, os
st, part, parts, samp, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4], sys.argv[5]
p = subprocess.Popen(['./hs/target/release/rustduck'], stdin=-1, stdout=-1, text=True)
def w(t): p.stdin.write(t); p.stdin.flush()
w('setoption name Hash value 16\nhist arms ' + ' '.join(sys.argv[6:]) + f'\nhist sample {samp}\n')
with open(f'{out}.{part}', 'w') as h:
    for l in open(st):
        i, ply, fen, mv = l.rstrip('\n').split(';'); ply = int(ply); mv = mv.split()
        if int(i) % parts != part: continue
        w('ucinewgame\n')
        for t in range(4):
            w(f'position fen {fen} moves {" ".join(mv[:ply + 2 * t])}\ngo nodes 100000\n')
            while not (x := p.stdout.readline()).startswith('bestmove'):
                if not x: raise SystemExit('died')
        w('hist dump\n'); h.write(f'G {i}\n')
        while (x := p.stdout.readline()) != 'dumpok\n':
            if not x: raise SystemExit('died')
            h.write(x)
        h.flush()
