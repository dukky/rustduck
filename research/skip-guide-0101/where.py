# where.py : where does the guide keep anything? quiets without check, by depth and static value
from forms import *; from head_marks import marks
D,W=view('a0'); z,wo=marks(D); s=(D['cls']>=4)&(D['chk']==0)&(D['n_depth']<=8); k=(z+wo>-180/64); w=W[np.minimum(D['n_depth'],14).astype(int)]; H=(w*D['truth'])[s&k].sum(); N_=s.sum()
E=[-9999,-700,-400,-250,-160,-100,-60,-30,0,30,9999]
for d in range(1,7):
    for a,b in zip(E,E[1:]):
        x=s&(D['n_depth']==d)&(D['se']>=a)&(D['se']<b)
        if x.sum()>N_*.002: print(d,a,b,f'rows {x.sum()/N_*100:5.1f}% kept {k[x].mean()*100:5.1f}% main keeps {(D["code"][x]==0).mean()*100:5.1f}% share of the good kept {(w*D["truth"])[x&k].sum()/H*100:5.1f}% matter {D["truth"][x].mean()*100:.2f}%')
