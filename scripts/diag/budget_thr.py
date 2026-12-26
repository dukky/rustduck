import sys,numpy as np;sys.path.insert(0,'../budget/scripts/diag')
from budget_fit import *
d,g=load(['d0.txt','d1.txt']);y=d['beats'];z=np.load('z.npz');b=np.log2(1+2.0**-z['z0'])
print('depth: bits line with the hits lost of main -> skipped; with the skipped share of main -> hits lost')
for dep in range(1,9):
    m=(d['depth']==dep)&(d['node']>0);bb=b[m];yy=y[m];gm=d['gone'][m]>0;h=yy.sum()
    t1=np.quantile(bb,1-gm.mean()); hb=np.sort(bb[yy==1]); lost=yy[gm].sum(); t2=hb[int(h-lost)-1] if lost<h else 0
    print(dep,f"main skip {gm.mean():.3f} lost {lost/h:.3f} ({int(lost)}) | same skip: line {t1:.1f} lost {yy[bb>t1].sum()/h:.3f} | same loss: line {t2:.1f} skip {(bb>t2).mean():.3f}")
    for nm,q in (('cut',d['node'][m]==1),('all',d['node'][m]==2),('quiet',(d['stage'][m]==3)),('badcap',d['stage'][m]==4),('good',d['stage'][m]==1),('killer',d['stage'][m]==2)):
        print(f"     {nm:6s} n {q.sum():6d} hit {yy[q].mean():.4f} main skips {gm[q].mean():.3f}, line1 {(bb[q]>t1).mean():.3f}")
