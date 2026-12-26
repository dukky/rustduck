import sys,numpy as np;sys.path.insert(0,'../budget/scripts/diag')
from budget_fit import *
d,g=load(['d0.txt','d1.txt']);y=d['beats'];z=np.load('z.npz');b=np.log2(1+2.0**-z['z1'])
k=(d['gone']==0)
print('mean reduction of main by depth and bits (searched moves only)');edges=[0,2,4,6,8,10,12,14,30]
for nd in (0,1,2):
  print('node',nd)
  for dep in (3,4,5,6,8,10,12,14):
    m=k&(d['depth']==dep)&(d['node']==nd); print(f'{dep:3d} {d["red"][m].mean():.2f} |',' '.join(f"{d['red'][m&(b>=a)&(b<c)].mean():.1f}({(m&(b>=a)&(b<c)).sum()})" if (m&(b>=a)&(b<c)).sum()>30 else '-' for a,c in zip(edges,edges[1:])))
# least squares of main's reduction: how much of it is explained by bits
m=k&(d['depth']>=3)&(d['node']>0); ld=np.log2(d['depth'])-3
A=np.column_stack([np.ones(len(y)),b,b*ld,ld,d['node']==1])[m];w,res,_,_=np.linalg.lstsq(A,d['red'][m],rcond=None);print('fit const bits bits*ld ld cut',w.round(3),'r2',1-res/((d['red'][m]-d['red'][m].mean())**2).sum())
