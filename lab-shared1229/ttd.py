# ttd.py POS COUNT DEPTH "name|bin|threads|Opt=v,.." ... : nodes and time to a depth, arms interleaved position by position; geometric means against the first arm; tree counters
import sys,math,re,random
from eng import *
pos,cnt,d,*arms=sys.argv[1:]; P=[l.rstrip().split(';')[1] for l in open(pos)]; P=P[::max(1,len(P)//int(cnt))]; R={}; C={}; E={}
for a in arms:
    n,b,t,o=a.split('|'); E[n]=Eng('./'+b,[('Hash',64),('Threads',t),('TreeStats',1)]+[x.split('=') for x in o.split(',') if x]); R[n]=[]; C[n]=[0]*5; E[n].go(P[0],'depth 6')
rnd=random.Random(5); names=list(E)
for p in P:
    rnd.shuffle(names)
    for a in names:
        e=E[a]; c=C[a]; e.new(); e.w('position '+p); e.w('go depth '+d); N=T=0
        while not (l:=e.p.stdout.readline()).startswith('bestmove'):
            if not l: raise SystemExit('died')
            if 'string tree' in l: c[:]=[x+int(y) for x,y in zip(c,re.findall(r'\d+',l))]
            x=l.split()
            if x[:2]==['info','nodes']: N=int(x[2])
            if 'nodes' in x and 'depth' in x: N=int(x[x.index('nodes')+1]); T=max(1,int(x[x.index('time')+1]))
        R[a].append((N,T))
for e in E.values(): e.quit()
f=R[arms[0].split('|')[0]]
for a in arms:
    n=a.split('|')[0]; r=R[n]
    def g(k):
        v=[math.log(x[k]/y[k]) for x,y in zip(r,f)]; m=sum(v)/len(v); s=(sum((x-m)**2 for x in v)/len(v)/len(v))**.5; return '%.3f [%.3f, %.3f]'%(math.exp(m),math.exp(m-2*s),math.exp(m+2*s))
    N=sum(x[0] for x in r); T=sum(x[1] for x in r); c=C[n]; t=int(a.split('|')[2])*10
    print(f'{n:12s} nodes x{g(0)} time x{g(1)} nps {N/T/1000:.2f}M'+(f' opened/kn {1000*c[0]/N:.0f} joined {1000*c[1]/N:.0f} idle {c[2]/T/t:.1f}% wait {c[3]/T/t:.1f}% lost {100*c[4]/N:.1f}%' if c[0] else ''),flush=True)
