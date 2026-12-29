# an.py POS JUDGE BASE RESULTS... : loss of each arm and difference to BASE, by line
import sys,numpy as np
pos,jf,base,*fs=sys.argv[1:]; P=lambda x:1/(1+np.exp(-np.clip(x,-3000,3000)/300)); J={}
for l in open(jf): k,m,s=l.split(); J.setdefault(int(k),{})[m]=float(s)
g=np.array([int(l.split(';')[0]) for l in open(pos)]); u,inv=np.unique(g,return_inverse=True); c=np.bincount(inv)
W=np.random.default_rng(3).integers(0,len(u),(4000,len(u)))
def ci(x): s=np.bincount(inv,x); b=s[W].sum(1)/c[W].sum(1); return '%+.3f [%+.3f, %+.3f]'%(100*x.mean(),*(100*np.percentile(b,[2.5,97.5])))
def load(f):
    M=[l.split()[1] for l in open(f)]; return np.array(M),np.array([0. if k not in J else P(max(J[k].values()))-P(J[k][m]) for k,m in enumerate(M)])
bm,bl=load(base); print('positions',len(g),'lines',len(u),'base',base,'loss %.3f'%(100*bl.mean()))
for f in fs:
    m,l=load(f); print(f'{f:28s} loss {100*l.mean():.3f}  minus base {ci(l-bl)}  moves differ {100*np.mean(m!=bm):.0f}%',flush=True)
