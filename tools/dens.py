# how rare are formulas that fire much like "e > 60 d" among random ones? (synthetic node inputs)
import random,sys
from gp import *
r=random.Random(5)
def smp():
    d=min(12,1+int(r.expovariate(.6))); ttm=r.random()<.5
    return dict(e=int(r.gauss(0,250)),d=d,imp=int(r.random()<.45),delta=int(r.gauss(0,80)),corr=int(r.gauss(0,20)),cut=int(r.random()<.5),ttm=int(ttm),ttpv=int(r.random()<.08),ttd=-20 if r.random()<.45 else r.randint(-4,1),pc=r.randint(6,32),th=int(r.random()<.12),ply=r.randint(2,20))
X=[smp() for _ in range(300)]; W=[x['e']>60*x['d'] for x in X]; F=[x['e']>200 for x in X]
def f(t,x):
    if not isinstance(t,tuple): return x[t] if isinstance(t,str) else t
    o=t[0]; a=f(t[1],x)
    if o=='neg': return -a
    if o=='abs': return abs(a)
    b=f(t[2],x)
    if o=='if': return b if a>0 else f(t[3],x)
    return {'+':a+b,'-':a-b,'*':a*b,'/':0 if b==0 else int(a/b),'min':min(a,b),'max':max(a,b),'>':int(a>b)}[o]
def j(A,B): u=sum(a or b for a,b in zip(A,B)); return sum(a and b for a,b in zip(A,B))/u if u else 0
print('flat 200 against target',round(j(F,W),2)); n=200000; c={.6:0,.7:0,.8:0,.9:0}; ex={}
for _ in range(n):
    t=tree(r,NODE,r.choice([1,2,3,3])); P=[f(t,x)>0 for x in X]; s=j(P,W)
    for k in c:
        if s>=k: c[k]+=1; ex.setdefault(k,[]).append(rpn(t))
for k in c: print(k,c[k],'1 in',n//max(1,c[k]),ex.get(k,[])[:3])
