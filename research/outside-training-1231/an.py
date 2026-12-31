import numpy as np, glob, os, itertools
t=np.loadtxt('q.truth'); sg=lambda x:1/(1+np.exp(-np.clip(x,-40,40)))
V={os.path.basename(f)[:-4]:np.load(f) for f in glob.glob('all/*.npy')}
half=np.arange(len(t))%2
def scale(v,y):
    ks=np.exp(np.linspace(np.log(.002),np.log(.02),181)); e=[((sg(v*k)-y)**2).mean() for k in ks]; return ks[int(np.argmin(e))]
S={}
for n,v in V.items():
    p=np.empty(len(t))
    for h in (0,1): p[half==h]=sg(v[half==h]*scale(v[half!=h],t[half!=h]))
    S[n]=p
names=['old','new','a-s1','a-s2','ctl-s1','ctl-s2','q4-s1','q4-s2','l5-s1','mix-s1','mix-s2','rel512c','rel256c','rel256','h1024-rel512c','h1024-rel256c']
E={n:S[n]-t for n in names}; rng=np.random.default_rng(1); B=rng.integers(0,len(t),(500,len(t)))
def mse(e): return 1e3*(e**2).mean()
print('corr sign check',np.corrcoef(V['new'],t)[0,1]); 
for n in names: print(f'{n:14s} {mse(E[n]):.3f} scale {1/scale(V[n],t):.0f}')
def pair(a,b,w=.5):
    ea,eb=E[a],E[b]; m=((1-w)*ea+w*eb)**2; d=(ea-eb)**2; base=ea**2; av=(ea**2+eb**2)/2
    g=100*(m.mean()/base.mean()-1); ga=100*(m.mean()/av.mean()-1); bs=100*(m[B].mean(1)/base[B].mean(1)-1)
    print(f'{a:13s}+{b:13s} w{w:.2f}: disagreement {100*d.mean()/av.mean():5.1f}% of error, corr {np.corrcoef(ea,eb)[0,1]:.3f}, mix v first {g:+.1f} [{np.percentile(bs,2.5):+.1f},{np.percentile(bs,97.5):+.1f}], v mean of both {ga:+.1f}')
print('seeds'); 
for p in [('a-s1','a-s2'),('ctl-s1','ctl-s2'),('q4-s1','q4-s2'),('mix-s1','mix-s2')]: pair(*p)
print('one 1/10 change, own clip'); pair('rel256','rel256c'); pair('rel512c','rel256c'); pair('h1024-rel512c','rel512c'); pair('h1024-rel512c','h1024-rel256c'); pair('rel512c','a-s1',.35); pair('rel512c','a-s1'); pair('a-s1','ctl-s1'); pair('a-s1','mix-s1'); pair('h1024-rel512c','new')
print('full'); pair('new','old',.35); pair('new','old'); pair('new','rel512c',.35);pair('new','rel512c',.2); pair('new','h1024-rel512c',.35);pair('new','h1024-rel512c',.2); pair('new','a-s1',.2)
def grp(l):
    m=np.mean([E[n] for n in l],0); a=np.mean([mse(E[n]) for n in l]); print(l,f'mean alone {a:.3f} together {mse(m):.3f} {100*(mse(m)/a-1):+.1f}%; best alone {min(mse(E[n]) for n in l):.3f}')
grp(['a-s1','a-s2','mix-s1','mix-s2']); grp(['rel512c','rel256c','rel256','h1024-rel512c','h1024-rel256c']); grp(['new','rel512c','h1024-rel512c']); grp(names)
# cross-fitted stack
X=np.stack([E[n]+t for n in names],1); p=np.empty(len(t))
for h in (0,1):
    tr=half!=h; A=X[tr]; w=np.linalg.solve(A.T@A+1*np.eye(A.shape[1]),A.T@t[tr]); p[~tr]=X[~tr]@w
print('stack of all, cross-fitted',mse(p-t), 100*(mse(p-t)/mse(E['new'])-1)); print(dict(zip(names,w.round(2))))
