# games.py OUT PAIRS SLOTS SEED "bin|threads|limit|Opt=v,.." "bin|threads|limit|.."   lockstep games: one-thread searches run 8 at a time, others 8//threads
import sys,os,random,time,chess,numpy as np
from concurrent.futures import ThreadPoolExecutor
from eng import *
out,pairs,slots,seed,*S=sys.argv[1:]; pairs,slots,seed=int(pairs),int(slots),int(seed); S=[s.split('|') for s in S]
B=[l.split(';')[0].strip() for l in open(os.path.expanduser('~/smp/UHO_Lichess_4852_v1.epd')) if l.strip()]
random.Random(1228).shuffle(B); B=B[100000+seed*3000:100000+seed*3000+pairs]
Q=[(i,c) for i in range(pairs) for c in (0,1)][::-1]
def mk(s): return Eng('./'+s[0],[('Hash',64),('Threads',s[1]),('Move Overhead',0)]+[x.split('=') for x in s[3].split(',') if x])
class G: pass
def start(g):
    if not Q: g.on=False; return
    g.i,g.c=Q.pop(); g.b=chess.Board(' '.join(B[g.i].split()[:4])+' 0 1'); g.base=g.b.fen(); g.ms=[]; g.win=[0,0]; g.dr=0; g.on=True
    for e in g.e: e.new()
L=[]
f=open(out,'w'); T0=time.time()
for _ in range(slots): g=G(); g.e=[mk(s) for s in S]; start(g); L.append(g)
def side(g): return (0 if g.b.turn==chess.WHITE else 1)^g.c      # engine to move
def step(g):
    k=side(g); m,s,n,t,d=g.e[k].go('fen '+g.base+(' moves '+' '.join(g.ms) if g.ms else ''),S[k][2])
    g.b.push_uci(m); g.ms.append(m); r=None
    x=s if k==0 else -s                                             # from engine 0
    g.win=[g.win[0]+1 if x>=600 else 0, g.win[1]+1 if x<=-600 else 0]; g.dr=g.dr+1 if abs(s)<=10 else 0
    o=g.b.outcome(claim_draw=False)
    if g.b.is_repetition(3) or g.b.halfmove_clock>=100 and not g.b.is_checkmate(): r=.5
    elif o: r=.5 if o.winner is None else float((o.winner==chess.WHITE)==(g.c==0))
    elif g.win[0]>=6: r=1.
    elif g.win[1]>=6: r=0.
    elif g.dr>=16 and len(g.ms)>=60: r=.5
    if r is not None: f.write(f'{g.i} {g.c} {r} {len(g.ms)}\n'); f.flush(); start(g)
def report():
    D={}
    for l in open(out): i,c,r,_=l.split(); D.setdefault(i,[]).append(float(r))
    v=np.array([sum(x)/2 for x in D.values() if len(x)==2])
    if len(v)<4: return
    m,se=v.mean(),v.std(ddof=1)/len(v)**.5; E=lambda p:-400*np.log10(1/min(max(p,1e-3),1-1e-3)-1)
    print(out,'games',2*len(v),'score %.3f Elo %+.1f [%+.1f, %+.1f]'%(m,E(m),E(m-1.96*se),E(m+1.96*se)),'%.0f s'%(time.time()-T0),flush=True)
n=0
X={k:ThreadPoolExecutor(max(1,8//int(S[k][1]))) for k in(0,1)}
while any(g.on for g in L):
    k=n%2; w=[g for g in L if g.on and side(g)==k]; list(X[k].map(step,w)); n+=1
    if n%600==0: report()
report()
for g in L:
    for e in g.e: e.quit()
