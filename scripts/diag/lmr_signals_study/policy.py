from feat import *
import sys
from sklearn.linear_model import LogisticRegression, Ridge
def cur(d,cut=2240): return d.raw
def table(d,div=1940,base=-260): 
    dd=d.depth.clip(1,63); return np.round((np.log(dd)*np.log(d.idx.clip(1,63))*1000/div+base/1000)*1024)
PRICE=dict(all=1.0,cut=0.8,pv=1.05)
def replay(d):
    """arrays S[n,12], N[n,12]; usable rows: every arm present"""
    S=d[[f's{k}' for k in range(12)]].values; N=d[[f'n{k}' for k in range(12)]].values
    cap=np.minimum(d.depth.values-2,11).astype(int)
    ok=np.array([not np.isnan(S[i,:cap[i]+1]).any() for i in range(len(d))])
    return S,N,cap,ok
def score(d,S,N,cap,rr,wt):
    """rr = wanted reduction, 1/1024 ply -> nodes and priced misses, per weighted move"""
    r=np.clip((rr+512)//1024,0,cap).astype(int); i=np.arange(len(d))
    s=S[i,r]; high=S[:,0]>0
    n=N[i,r]+np.where((r>0)&(s>0),N[:,0],0)
    kind=np.where(d.pv==1,PRICE['pv'],np.where(d.cut==1,PRICE['cut'],1.))
    miss=high&(s<=0)
    return (n*wt).sum()/wt.sum(),(miss*kind*wt).sum()/wt.sum(),r
