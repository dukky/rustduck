"""sharecount.py ENGINE FENS PART PARTS LOG [OPTION=VALUE ...]: 10,000-node searches of every PARTS-th fen, fresh game each; the engine writes its counts to LOG."""
import sys, subprocess, os
eng, fens, part, parts, log = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]
if os.path.exists(log): os.remove(log)
p = subprocess.Popen([eng], stdin=-1, stdout=-1, text=True, env={**os.environ, 'RUSTDUCK_AIDLOG': log})
p.stdin.write('uci\nsetoption name Hash value 32\nsetoption name AidOn value 1\n' + ''.join('setoption name {} value {}\n'.format(*o.split('=')) for o in sys.argv[6:]))
for i, l in enumerate(open(fens)):
    if i % parts != part: continue
    p.stdin.write(f'ucinewgame\nposition fen {l.strip()}\ngo nodes 10000\n'); p.stdin.flush()
    while True:
        o = p.stdout.readline()
        if not o: raise SystemExit('engine died')
        if o[:2] in ('D ', 'A '): print(i, o, end='')
        if o.startswith('bestmove'): print('B', i, o.split()[1]); break
p.stdin.write('quit\n'); p.stdin.flush(); p.wait()
