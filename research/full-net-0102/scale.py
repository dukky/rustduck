import numpy as np
B='/tmp/fn/out/'
for v in ('val-g10','val-t80-mar'):
    m=np.fromfile(B+v+'.main',np.float32).astype(float)*400
    for n in ('bl','e32','c1','c2'):
        x=np.fromfile(B+v+'.'+n,np.float32).astype(float)*400
        k=np.abs(m)<400
        print(v,n,'slope of this net on main, |main|<400: %.3f'%((m[k]*x[k]).sum()/(m[k]**2).sum()),'all<1500 %.3f'%((m[np.abs(m)<1500]*x[np.abs(m)<1500]).sum()/(m[np.abs(m)<1500]**2).sum()))
