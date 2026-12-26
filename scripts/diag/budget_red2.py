# reduction per move under main and the budget, weighted by node cost, split by class; which hits get reduced more than in main
import sys,numpy as np;sys.path.insert(0,'../budget/scripts/diag')
from budget_fit import *
d,g=load(['d0.txt','d1.txt']);y=d['beats'];n,X=feats(d,True);w=logit(X,y);b=np.log2(1+np.exp(-(X@w)))
l8=np.log2(d['depth'])-3; dep=d['depth']
def new(S=.33,sh=.175,B=0,cut=1.0): 
    c=np.maximum(0,B+cut*(d['node']==1)+(S+sh*np.minimum(l8,0))*b); return np.clip(np.floor(c+.5),0,np.maximum(dep-2,0))
r=new();k=(d['gone']==0)&(dep>=3)
for nm,q in (('quiet',d['stage']==3),('killer',d['stage']==2),('good cap',d['stage']==1),('bad cap',d['stage']==4)):
  for nd in (0,1,2):
    m=k&q&(d['node']==nd); h=m&(y==1)
    print(f"{nm:8s} node {nd} n {m.sum():6d} hit {y[m].mean():.4f} plies off main {d['red'][m].mean():.2f} new {r[m].mean():.2f} | hits: main {d['red'][h].mean():.2f} new {r[h].mean():.2f} | idx2-3 main {d['red'][m&(d['idx']<3)].mean():.2f} new {r[m&(d['idx']<3)].mean():.2f}")
# nodes a full depth search of the move costs, by depth
for q in (4,6,8,10,12): print(q, d['nodes'][dep==q].mean().round(1), d['nodes'][(dep==q)&(y==1)].mean().round(1))
