# gp2.py log slot base_opts mode(evolve|random) seed seconds [seed programs file]
# As gp.py, but the later stages search 25,000 nodes, and workers with the same log share one population.
# Log lines: stage, losses x100 by stage (comma separated), program, core seconds.
import random,sys,time,os
from uci import E
from gp import *
RUNG=[(0,150,5000),(150,600,5000),(0,600,25000),(600,2400,25000)]
if __name__=='__main__':
    out,slot,b,mode,seed,secs=sys.argv[1:7]; r=random.Random(int(seed)); I=NODE if slot=='RuleNode' else MOVE
    T=load(0,2400); e=E(); B=base(b); t0=time.time(); open(out,'a').close(); fin=open(out)
    q=[parse(l.split()[0]) for l in open(sys.argv[7])][::-1] if len(sys.argv)>7 else []
    pop=[]; seen=set(); sig=set(); rung=[[] for _ in RUNG]
    key=lambda i:(-i['s'],i['f']+2e-4*size(i['t']))
    def sync():
        global pop
        for l in fin:
            g,F,s,_=l.split(); F=[float(x) for x in F.split(',')]; seen.add(s)
            for i,f in enumerate(F): rung[i].append(f)
            pop.append({'t':parse(s),'s':int(g),'f':F[-1]})
        if len(pop)>80:
            pop.sort(key=key); pop=pop[:60]+r.sample(pop[60:],min(20,len(pop)-60))
    pick=lambda:min(r.sample(pop,min(6,len(pop))),key=key)['t']
    while time.time()-t0<float(secs):
        sync()
        if q: t=q.pop()
        elif mode=='random' or len(rung[0])<80: t=tree(r,I,r.choice([1,2,3,3]))
        else:
            t=pick()
            if r.random()<.3: u=pick(); t=put(t,r.choice(list(paths(t))),at(u,r.choice(list(paths(u)))))
            else:
                t=mutate(r,I,t)
                if r.random()<.3: t=mutate(r,I,t)
        s=rpn(t)
        if size(t)>25 or s in seen or not isinstance(t,tuple): continue
        seen.add(s); F=[]; L=[]; t1=time.time(); dup=False; pn=0
        for g,(lo,hi,n) in enumerate(RUNG):
            if n!=pn: L=[]; pn=n
            a,m=ev(e,{**B,slot:s},T[lo:hi],n); L+=a; F.append(100*sum(L)/len(L))
            if g==0:
                k=tuple(m); dup=k in sig; sig.add(k)
                if dup: break
            z=sorted(rung[g]+[F[g]])
            if len(z)<6 or F[g]>z[len(z)//3]: break
        if dup: continue
        with open(out,'a') as o: o.write(f'{g} {",".join("%.4f"%f for f in F)} {s} {time.time()-t1:.1f}\n')
