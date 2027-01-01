import re,warnings; warnings.filterwarnings('ignore')
s=open('glfit.py').read(); exec(s[:s.index("X=np.stack")])
m0=d<=3; print('depth 1-3 only: %.1f%% of moves'%(100*m0.mean()))
def sh(n,s_): show(n,np.where(m0,s_,-1e9))
sh('now, depth 1-3',sem+g1); sh('now + see, depth 1-3',np.where(see==1,sem+g1,-9e8))
for pre in (-150,-100,-60):
    P=m0&(sem+g1>pre); print(f'pre-gate {pre}: passes {100*P[te].mean():.1f}%, holds {100*r[te&P].sum()/r[te].sum():.1f}% of the right')
    for nm,C in (('esc bad att see d1',[np.clip(sem,-250,150),np.clip(g1,-150,300),esc,bad,att>0,att>1,att>2,see,d==1]),('the same without attacks',[np.clip(sem,-250,150),np.clip(g1,-150,300),esc,bad,see,d==1]),('see d1',[np.clip(sem,-250,150),np.clip(g1,-150,300),see,d==1]),('+ g2 hist',[np.clip(sem,-250,150),np.clip(g1,-150,300),esc,bad,att>0,att>1,att>2,see,d==1,np.clip(g2,-150,150),hist/16384])):
        Z=np.stack(C,1).astype(float); k=Z[:,:].std(0); t=~te&P; lr=LR(C=100,max_iter=500).fit((Z/k)[t],r[t]); c=lr.coef_[0]/k; f=Z@c+lr.intercept_[0]
        sh(f'pre {pre}, {nm}',np.where(P,f,-9e8)); u=c/c[0]; print('      in units of static:',np.round(u,2),'1/nat',round(1/c[0],1),'zero',round(lr.intercept_[0]/c[0],1))
