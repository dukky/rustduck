import sys; sys.argv=['x']
from dt_sweep import *
J=[l.strip().split(', ') for l in open('deadterms-tune/tune/ob-joint-1223.txt') if l.strip()]
e=E('./dt_joint',64)
for k,_,v,*r in J: e.set(k,v)
PP=P[::2]
def run2(lim): return [e.go(p,lim) for p in PP]
for lim in ['nodes 400000']:
    base=run2(lim); print('base',lim,flush=True)
    for k,_,v,lo,hi,c,_ in J:
        if k.startswith(('Tm','NodeTm')): continue
        v=float(v);c=float(c); out=[]
        for x in (c*0.25,-c*0.25,c,-c):
            w=int(v+x+0.5); e.set(k,w); r=run2(lim); out.append((w,)+cmp(base,r)); e.set(k,v:=float(v)) if False else e.set(k,int(v))
        print(k,int(v),'c',c,out,flush=True)
