# timing.py PAIRS : time per node of each setting against the base, side by side: 4 processes at once, settings in turn on the same
# 24 positions, 400,000 nodes each, order reversed every round. One ratio a round and process; interval from those.
import subprocess,sys,time,random
from concurrent.futures import ThreadPoolExecutor as T
ARMS={'base again':'','K margin 0':'SurvKeep=1 SurvGate=0','K margin 15':'SurvKeep=1 SurvGate=15','K margin 30':'SurvKeep=1 SurvGate=30','K plain':'SurvKeep=1'}
P=[l.rstrip('\n').split(';')[4] for l in open('pos.txt')]; random.seed(5); P=random.sample(P[7000:],96)
def eng(o):
    p=subprocess.Popen(['./survg'],stdin=-1,stdout=-1,text=True)
    for x in ('Hash=64 '+o).split(): p.stdin.write('setoption name %s value %s\n'%tuple(x.split('=')))
    p.stdin.flush(); return p
def go(p,q,o):
    for x in ('SurvKeep=0 SurvGate=10000 '+o).split(): p.stdin.write('setoption name %s value %s\n'%tuple(x.split('=')))
    p.stdin.write(f'ucinewgame\nisready\n'); p.stdin.flush()
    while p.stdout.readline().strip()!='readyok': pass
    p.stdin.write(f'position fen {q}\ngo nodes 400000\n'); p.stdin.flush(); t=time.perf_counter(); n=0
    while not (l:=p.stdout.readline()).startswith('bestmove'):
        if not l: raise SystemExit('engine died')
        w=l.split()
        if 'nodes' in w: n=int(w[w.index('nodes')+1])
    return (time.perf_counter()-t)/max(n,1)
def run(w):
    E={'base':''}|ARMS; e=eng(''); out={k:[] for k in ARMS}
    for r in range(int(sys.argv[1])):
        q=P[(w*24+r)%96]; ks=list(E); ks=ks if r%2 else ks[::-1]; t={k:go(e,q,E[k]) for k in ks}
        for k in ARMS: out[k].append(t[k]/t['base'])
    e.stdin.write('quit\n'); e.stdin.flush()
    return out
with T(4) as t: O=list(t.map(run,range(4)))
for k in ARMS:
    x=sorted(v for o in O for v in o[k]); n=len(x); B=sorted(sorted(random.choices(x,k=n))[n//2] for _ in range(1000))
    print(f'{k:12s} time a node {100*(x[n//2]-1):+.1f}% [{100*(B[25]-1):+.1f}, {100*(B[974]-1):+.1f}] median of {n}',flush=True)
