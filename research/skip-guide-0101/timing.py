# timing.py ENGINE PAIRS PROCESSES "opts" ... : time a node of each setting against the switches off: the settings in turn on the same position in the same process, order reversed every round
import subprocess,sys,time,random
from concurrent.futures import ThreadPoolExecutor as T
eng_,R,W=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]); ARMS=sys.argv[4:]; OFF='SurvKeep=0 SurvGate=10000 Guide=0 GuidePart=0 GuideSkip=180 GuideSkipMore=100000 GuideBand=25 LateSkip=0 SurvLight=0'
P=[l.rstrip('\n').split(';')[4] for l in open('pos.txt')]; random.seed(5); P=random.sample(P[7000:],96)
def go(p,q,o):
    for x in (OFF+' '+o).split(): p.stdin.write('setoption name %s value %s\n'%tuple(x.split('=')))
    p.stdin.write('ucinewgame\nisready\n'); p.stdin.flush()
    while p.stdout.readline().strip()!='readyok': pass
    p.stdin.write(f'position fen {q}\ngo nodes 300000\n'); p.stdin.flush(); t=time.perf_counter(); n=0
    while not (l:=p.stdout.readline()).startswith('bestmove'):
        w=l.split()
        if 'nodes' in w: n=int(w[w.index('nodes')+1])
    return (time.perf_counter()-t)/300000
def run(w):
    e=subprocess.Popen([eng_],stdin=-1,stdout=-1,text=True); e.stdin.write('setoption name Hash value 64\n'); out=[[] for _ in ARMS]
    for r in range(R):
        q=P[(w*24+r)%96]; ks=['']+ARMS; o=list(range(len(ks))); o=o if r%2 else o[::-1]; t={k:go(e,q,ks[k]) for k in o}
        for k in range(len(ARMS)): out[k].append(t[k+1]/t[0])
    e.stdin.write('quit\n'); e.stdin.flush(); return out
with T(W) as t: O=list(t.map(run,range(W)))
for k,a in enumerate(ARMS):
    x=sorted(v for o in O for v in o[k]); n=len(x); B=sorted(sorted(random.choices(x,k=n))[n//2] for _ in range(1000)); print(f'{a:60} time a node {100*(x[n//2]-1):+.1f}% [{100*(B[25]-1):+.1f}, {100*(B[974]-1):+.1f}] median of {n}',flush=True)
