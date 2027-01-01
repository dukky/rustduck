import numpy as np
sg=lambda x:1/(1+np.exp(-np.clip(x,-40,40)))
def scale(v,y):
    lo,hi=5e-4,5e-2;g=.618;f=lambda k:((sg(v*k)-y)**2).mean()
    for _ in range(30):
        a,b=hi-g*(hi-lo),lo+g*(hi-lo)
        if f(a)<f(b):hi=b
        else:lo=a
    return (lo+hi)/2
H=np.loadtxt("o/held.txt");J=np.array([float(l.split("\t")[0]) for l in open("o/J.tsv")]);N=np.array([float(l.split("\t")[0]) for l in open("o/N.tsv")]);op=np.array([int(l.split("\t")[0]) for l in open("o/Nfull.tsv")]);n=len(H);rng=np.random.default_rng(1)
S={"T":(H[:,4],H[:,2],slice(0,n)),"J":(J,np.arange(len(J)),slice(n,n+len(J))),"N":(N,op,slice(n+len(J),None))}
import os,sys
A=[a for a in ["mob","fixed","file=odeep","many=250","broken=odeep","brokenmany=250"] if os.path.exists(f"o/{a}.end")]
for s,(t,c,k) in S.items():
    e=lambda p:(lambda v:(sg(v*scale(v,t))-t)**2)(np.loadtxt(p)[k]); o,d=e("o/base.end"),e("c/base.end"); u,i=np.unique(c,return_inverse=True);W=rng.multinomial(len(u),np.ones(len(u))/len(u),400);q=lambda x:W@np.bincount(i,x,len(u))
    st=q(o)-q(d); r=100*st/q(o); print(s,"old %.3f today %.3f step %.2f%% [%.2f, %.2f]"%(1e4*o.mean(),1e4*d.mean(),100*(1-d.mean()/o.mean()),*np.percentile(r,[2.5,97.5]))); E={a:e(f"o/{a}.end") for a in A}
    for a in A:
        g=q(o)-q(E[a]); print("  %-16s gain %+.2f%% [%+.2f, %+.2f]  share of the step %+.0f%% [%+.0f, %+.0f]"%(a,100*(1-E[a].mean()/o.mean()),*np.percentile(100*g/q(o),[2.5,97.5]),100*(o.mean()-E[a].mean())/(o.mean()-d.mean()),*np.percentile(100*g/st,[2.5,97.5])))
    for a,b in (("file=odeep","broken=odeep"),("many=250","brokenmany=250")):
        if a in E and b in E: g=q(E[b])-q(E[a]); print("  %s less broken: share %+.0f%% [%+.0f, %+.0f]"%(a,100*(E[b].mean()-E[a].mean())/(o.mean()-d.mean()),*np.percentile(100*g/st,[2.5,97.5])))
