import sys,numpy as np;sys.path.insert(0,'../budget/scripts/diag')
from budget_fit import *
d,g=load(['d0.txt','d1.txt']);y=d['beats']
n,X=feats(d,False);w0=logit(X,y);z0=X@w0/np.log(2)
n,X=feats(d,True);w1=logit(X,y);z1=X@w1/np.log(2)
np.savez('z.npz',z0=z0,z1=z1)
def cost(z,B,S): return np.maximum(0,B+S*np.log2(1+2.0**-z))
for B,S,sk in ((-.5,.3,0),(-.5,.4,0),(0,.2,0)):
    print('B,S,skip',B,S,sk)
    nz=d['node']>0
    for dep in range(1,13):
        m=(d['depth']==dep)&nz; my=y[m].sum()
        gm=d['gone'][m]>0; c0=cost(z0[m],B,S); gb=(dep-1-c0)<-sk
        r=np.minimum(np.floor(cost(z1[m],B,S)+.5),dep-1)
        print(f"d{dep:2d} n{m.sum():6d} skipped main {gm.mean():.3f} new {gb.mean():.3f} | hits lost main {y[m][gm].sum()/my:.3f} new {y[m][gb].sum()/my:.3f} | left: plies off main {d['red'][m][~gm].mean():.2f} new {r[~gb].mean():.2f} | hits red. main {(d['red'][m]*y[m])[~gm].sum()/my:.2f} new {(r*y[m])[~gb].sum()/my:.2f}")
