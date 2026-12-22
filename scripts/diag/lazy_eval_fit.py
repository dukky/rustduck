"""Lazy-eval refit, step 2: least-squares weights (first half of the dump) and, per margin,
share of evals skipped / wrong / wrong by > 50 cp (second half). Needs numpy."""
import numpy as np
NO=-2**31
d=np.fromfile('d.bin',dtype=np.int32).reshape(-1,16); f=np.load('f.npy')
site,depth,fl,pr,raw,se,hi,alpha,src,aux,cap,mk,fr,to,pc,stm=d.T
comp=(src==2).sum()
ok=f[:,0]>0
half=len(d)//2; I=np.arange(len(d))
dec=(site!=2)&((src==2)|(src==3))
q=cap==0
w={}
for nme,s in (("quiet",q),("cap",~q)):
    tr=ok&s&(I<half)&(src!=3)
    X=np.c_[np.ones(tr.sum()),f[tr][:,1:5]]; y=np.clip(f[tr][:,6],-400,400)
    w[nme]=np.linalg.lstsq(X,y,rcond=None)[0]; print(nme,w[nme].round(2),"resid sd",(y-X@w[nme]).std().round(),"vs T only",(y-f[tr][:,1]).std().round())
te=ok&dec&(I>=half)
X=np.c_[np.ones(te.sum()),f[te][:,1:5]]
g=np.where(q[te],X@w["quiet"],X@w["cap"])
allc=((src==2)&(I>=half)).sum()
H=hi[te];Sx=se[te];isn=site[te]==0;el=((fl[te]&2)>0)|~isn;Q=q[te];dp=depth[te]
base=-pr[te]+(se-raw)[te]
for nme,gg in (("T only",f[te][:,1]),("full",g)):
    pred=base-gg
    print(nme)
    for K in (25,50,75,100,125,150,200):
        sk=el&(pred-K>=H); 
        def z(a):
            m=sk&a; n=max(1,m.sum()); return "%.3f/%.3f/%.3f"%(m.sum()/allc,(m&(Sx<H)).sum()/n,(m&(Sx<H-50)).sum()/n)
        print(K,"all",z(sk),"nmQ",z(isn&Q),"nmC",z(isn&~Q),"qsQ",z(~isn&Q),"qsC",z(~isn&~Q),"d1",z(isn&(dp==1)&Q),"d2",z(isn&(dp==2)&Q),"d3+",z(isn&(dp>2)&Q))
print("ceiling true cuts",(el&(Sx>=H)).sum()/allc,"Q",(el&Q&(Sx>=H)).sum()/allc)
# LMR
l=ok&(site==2)&(I>=half)
X=np.c_[np.ones(l.sum()),f[l][:,1:5]]; g=np.where(q[l],X@w["quiet"],X@w["cap"])
thr=hi[l]; v=-raw[l]; pv=pr[l]+g
print("lmr share",l.sum()/allc,"P(true child eval>thr)",(v>thr).mean())
for K in (0,25,50,75,100,150):
    lo=pv+K<=thr; print(K,"low skip",lo.sum()/allc,"wrong",(lo&(v>thr)).sum()/lo.sum(),"high",(pv-K>thr).sum()/allc,"wrong",((pv-K>thr)&(v<=thr)).sum()/max(1,(pv-K>thr).sum()))
# margins of the true cuts
