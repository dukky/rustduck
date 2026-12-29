"""Values every legal move of every 7th position with an outside engine (UCI, WDL), 50,000 nodes a move: judge.py ENGINE POS OUT"""
import subprocess, sys
p = subprocess.Popen([sys.argv[1]], stdin=-1, stdout=-1, text=True, bufsize=1)
w = lambda s: p.stdin.write(s + '\n')
w('setoption name UCI_ShowWDL value true'); w('setoption name Hash value 64')
o = open(sys.argv[3], 'w')
for l in open(sys.argv[2]).read().split('\n')[:3500:7]:
    i, pos, mv = l.split('|'); w('ucinewgame'); w('position ' + pos); r = []
    for m in mv.split():
        m = m.split(':')[0]; w(f'go nodes 50000 searchmoves {m}'); v = None
        while not (s := p.stdout.readline()).startswith('bestmove'):
            t = s.split()
            if 'wdl' in t: k = t.index('wdl'); v = (int(t[k + 1]) + int(t[k + 2]) / 2) / 1000
        r.append(f'{m}:{v:.5f}')
    o.write(f'{i}|{pos}|{" ".join(r)}\n'); o.flush()
