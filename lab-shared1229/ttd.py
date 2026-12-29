# ttd.py POS COUNT DEPTH BIN "name|threads|Opt=v,.." ... : nodes and time to a depth, geometric means against the first arm; tree counters
import sys,math,re
from eng import *
pos,cnt,d,b,*arms=sys.argv[1:]; P=[l.rstrip().split(';')[1] for l in open(pos)]; P=P[::max(1,len(P)//int(cnt))]; R={}; C={}
for a in arms:
    n,t,o=a.split('|'); e=Eng('./'+b,[('Hash',64),('Threads',t),('TreeStats',1)]+[x.split('=') for x in o.split(',') if x]); r=[]; c=[0]*5
    e.go(P[0],'depth 6')
    for p in P:
        e.new(); e.w('position '+p); e.w('go depth '+d); N=T=0; ttd=(0,0)
        while not (l:=e.p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('died')
            if 'string tree' in l: c=[x+int(y) for x,y in zip(c,re.findall(r'\d+',l))]
            x=l.split()
            if x[:2]==['info','nodes']: N=int(x[2])
            if 'nodes' in x and 'depth' in x: N=int(x[x.index('nodes')+1]); T=max(1,int(x[x.index('time')+1]))
        r.append((N,T))
    e.quit(); R[n]=r; C[n]=c
f=R[arms[0].split('|')[0]]
for n,r in R.items():
    g=lambda k:math.exp(sum(math.log(x[k]/y[k]) for x,y in zip(r,f))/len(r))
    N=sum(x[0] for x in r); T=sum(x[1] for x in r); c=C[n]
    print(f'{n:14s} nodes x{g(0):.2f} time x{g(1):.3f} (sum time {T} ms, nps {N/T/1000:.2f}M)'+(f' opened/knode {1000*c[0]/N:.1f} joined {1000*c[1]/N:.1f} idle {c[2]/T/80:.1f}% wait {c[3]/T/80:.1f}% lost {100*c[4]/N:.1f}%' if c[0] else ''),flush=True)
