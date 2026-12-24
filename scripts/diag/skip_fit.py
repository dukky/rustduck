"""Additive Poisson fit of fail highs per node, cells held out by game; entry against eval margin against both."""
import glob,sys,collections,re
import numpy as np
from sklearn.linear_model import PoissonRegressor
P=sys.argv[1]; fs=sorted(glob.glob(f'skipd/{P}.*.[wb]')); G=sorted({int(f.split('.')[-2]) for f in fs}); rows=[]
nodes=collections.Counter()
for f in fs:
    g=int(f.split('.')[-2])
    for l in open(f):
        t=l.split()
        if t[0]=='C': rows.append([g]+[int(x) for x in t[1:7]]+[float(x) for x in t[7:]])
        elif t[0]=='T': nodes[g]+=float(t[1])
A=np.array(rows); g,rd,st,em,ev=A[:,0],A[:,1].clip(0,12).astype(int),A[:,2].astype(int),A[:,3].astype(int),A[:,4].astype(int)
late,cut=A[:,5].astype(int),A[:,6].astype(int); n=A[:,8]-A[:,7]; hi=A[:,10]; w,wf=A[:,12],A[:,13]
k=(n>0)&(st!=3); g,rd,st,em,ev,late,cut,n,hi,w,wf=(x[k] for x in (g,rd,st,em,ev,late,cut,n,hi,w,wf)); mv=A[k,7]
oh=lambda v:np.eye(int(v.max())+1)[v]
F={'eval margin':[rd*10+ev],'entry':[st*10+em,rd],'both':[rd*10+ev,st*10+em]}
if 1: F={'eval margin':F['eval margin'],'eval margin + move, node type':F['eval margin']+[late*2+cut],'entry':F['entry'],'entry + move, node type':F['entry']+[late*2+cut],'eval + entry':F['both'],'eval + entry + move, node type':F['both']+[late*2+cut]}
Q=np.array([.03,.05,.1,.15,.2,.3]); fold=np.array([G.index(x)%4 for x in g]); full=np.where(w>0,wf/np.maximum(w,1e-9)*mv,0)
rng=np.random.default_rng(0); B=[rng.integers(0,len(G),len(G)) for _ in range(300)]; gi=np.array([G.index(x) for x in g]); res={}
for nm,fs_ in F.items():
    X=np.hstack([oh(v) for v in fs_]); s=np.zeros(len(n))
    for f in range(4):
        tr=fold!=f; m=PoissonRegressor(alpha=1e-5,max_iter=50,solver='newton-cholesky').fit(X[tr],hi[tr]/n[tr]*1e3,sample_weight=n[tr]/n[tr].mean()); s[~tr]=m.predict(X[~tr])
    o=np.argsort(s); 
    def curve(wt,y): return np.interp(Q,np.r_[0,np.cumsum((n*wt)[o])/(n*wt).sum()],np.r_[0,np.cumsum((y*wt)[o])/(y*wt).sum()])
    one=np.ones(len(n)); res[nm]=(curve(one,hi),curve(one,full),np.array([curve(np.bincount(b,minlength=len(G))[gi].astype(float),hi) for b in B]))
print(P,'games',len(G),'share of nested nodes beyond visits:',' '.join('%5.0f%%'%(100*q) for q in Q))
for nm,(a,f,b) in res.items(): print('%-32s as played lost %%: %s | full depth: %s'%(nm,' '.join('%5.2f'%(100*x) for x in a),' '.join('%5.2f'%(100*x) for x in f)))
e=res['eval margin']
for nm in list(res)[1:]:
    r=res[nm][2]/e[2]; print('%-32s lost, ratio to eval margin alone: '%nm+'  '.join('%.2f [%.2f, %.2f]'%(res[nm][0][i]/e[0][i],*np.percentile(r[:,i],[2.5,97.5])) for i in range(1,6)))
