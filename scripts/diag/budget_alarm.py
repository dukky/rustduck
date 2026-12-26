# sparing reduced moves the model is surest about: hits found, false alarms, extra cost. Fit on even openings, judged on odd ones; samples weighted back to their true frequency
import sys,numpy as np;sys.path.insert(0,'../budget/scripts/diag')
from budget_fit import *
d,g=load(['d0.txt','d1.txt']);y=d['beats'];n,X=feats(d,True);tr=g%2==0;w=logit(X[tr],y[tr]);b=np.log2(1+np.exp(-(X@w)))
k=(g%2==1)&(d['gone']==0)&(d['red']>0)&(d['stage']!=1)&(d['stage']!=4);W=1/d['rate'];r=d['red']
from numpy import average as av
print('reduced quiets',k.sum(),'hits',y[k].sum(),'weighted hit rate',av(y[k],weights=W[k]))
H=(W*y)[k].sum(); 
# nodes: a reduced search costs about 2^(-0.75 r) of the full one (branching 1.68 a ply); hits are searched in full anyway if the reduced search sees them
full=(W*d['nodes']); red=full*1.68**(-r)
T=red[k].sum()
for t in (1,1.5,2,2.5,3,3.5,4,5,6):
    s=k&(b<t); h=(W*y)[s].sum(); f=(W*(1-y))[s].sum()
    if h: print(f'spare below {t} bits: {s.sum():6d} moves, hits found {h/H:.3f} (raw {int(y[s].sum())}), false alarms per hit {f/h:.1f}, extra cost of the reduced quiets {(full-red)[s&(y==0)].sum()/T:+.3f}')
