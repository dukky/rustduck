import numpy as np, glob, warnings, sys, time
warnings.filterwarnings('ignore')
from sklearn.ensemble import HistGradientBoostingRegressor as HR, HistGradientBoostingClassifier as HC
from sklearn.neural_network import MLPRegressor
T=1+16+32+128
def load(pre,lab):
    H=[];F=[];A=[]
    for k in range(6):
        L=[l.rstrip('\n') for l in open(f'{pre}{k}.txt')]; O=open(f'{lab}{k}.txt').read().split('\n')[:-1]; a=np.fromfile(f'{lab}{k}.bin','<f4').reshape(-1,T); p=0
        for l,o in zip(L,O):
            t=o.split(); n=1 if t[0]=='N' else 2
            H.append(t); F.append(l.split('|')[1].split()); A.append((k,p,n)); p+=n
        assert p==len(a) or len(O)<len(L),(p,len(a)); bins[pre,k]=a
    return H,F,A
bins={}
def acts(pre,A,which):
    return np.array([bins[pre,k][p+which] for k,p,_ in A],np.float32)
def fenf(F):
    r=[]
    for f in F: r.append([f[0].count(c) for c in 'PNBRQpnbrq'] if f[1]=='w' else [f[0].count(c) for c in 'pnbrqPNBRQ'])
    r=np.array(r,float); return np.c_[r,r.sum(1),[float(f[5]) if len(f)>5 else 0 for f in F]]
def expand(a,proj=True,inner=True):
    'bucket-wise first and second layer (three views), and the bucket-free random sums'
    z=a[:,1:17]; y=a[:,17:49]; c=np.clip(z,0,1); d=np.clip(y,0,1); X=[]
    if inner:
        V=np.c_[np.ones(len(a)),c,c*c,np.clip(z,-3,3),d,d*d,np.clip(y,-3,3)]; Z=np.zeros((len(a),8*V.shape[1]),np.float32); b=a[:,0].astype(int); w=V.shape[1]
        for k in range(8): m=b==k; Z[m,k*w:(k+1)*w]=V[m]
        X.append(Z)
    if proj: X.append(a[:,49:])
    return np.concatenate(X,1)
def shuf(X,key,seed=5):
    r=np.random.default_rng(seed); o=np.arange(len(X))
    for k in np.unique(key): i=np.where(key==k)[0]; o[i]=r.permutation(i)
    return X[o]
class Ridge:
    def __init__(s,X,y,l=30.): 
        s.m=X.mean(0); s.s=X.std(0)+1e-3; Z=(X-s.m)/s.s; s.y=y.mean(); s.w=np.linalg.solve(Z.T@Z+l*np.eye(Z.shape[1]),Z.T@(y-s.y))
    def predict(s,X): return np.clip((X-s.m)/s.s,-8,8)@s.w+s.y
class Net:
    def __init__(s,X,y):
        s.m=X.mean(0); s.s=X.std(0)+1e-3; s.a,s.b=y.mean(),y.std()+1e-9
        s.n=MLPRegressor(hidden_layer_sizes=(48,16),alpha=3e-3,batch_size=512,learning_rate_init=7e-4,max_iter=12,early_stopping=True,n_iter_no_change=2,random_state=1).fit(np.clip((X-s.m)/s.s,-5,5),(y-s.a)/s.b)
    def predict(s,X): return s.n.predict(np.clip((X-s.m)/s.s,-5,5))*s.b+s.a
def stacked(B,E,y,g,binary=False,mlp=True,raw=False):
    'held-out predictions: boosted trees on the base signals and on linear and small-net read-outs of base+extra (inner folds by line)'
    f=np.random.default_rng(0).permutation(g.max()+1)[g]%4; out=np.zeros(len(y)); X=np.c_[B,E].astype(np.float32) if E is not None else B.astype(np.float32)
    for k in range(4):
        tr=np.where(f!=k)[0]; te=np.where(f==k)[0]; P=np.zeros((len(y),1+mlp)); inn=f[tr]; ks=[j for j in range(4) if j!=k]
        for a in (ks[:1],ks[1:]):
            va=tr[np.isin(inn,a)]; fi=tr[~np.isin(inn,a)]
            for q,M in enumerate([Ridge]+[Net]*mlp):
                m=M(X[fi],y[fi]); P[va,q]=m.predict(X[va]); P[te,q]+=m.predict(X[te])/2
        S=np.c_[B,P]
        if raw: S=np.c_[X,P]
        par=dict(max_iter=120,learning_rate=.05,max_leaf_nodes=24,min_samples_leaf=60,l2_regularization=5.,early_stopping=False)
        out[te]=HC(**par).fit(S[tr],y[tr]).predict_proba(S[te])[:,1] if binary else HR(**par).fit(S[tr],y[tr]).predict(S[te])
    return out
def groups(l): return np.unique(np.array(l),return_inverse=True)[1]
def r2(y,p,m=None):
    if m is not None: y,p=y[m],p[m]
    return 1-((y-p)**2).sum()/((y-y.mean())**2).sum()
def ci(fn,g,n=300):
    u=g.max()+1; ix=np.split(np.argsort(g,kind='stable'),np.cumsum(np.bincount(g))[:-1]); r=np.random.default_rng(2)
    v=[fn(np.concatenate([ix[j] for j in r.integers(0,u,u)])) for _ in range(n)]; return '%+.1f [%+.1f, %+.1f]'%(100*fn(np.arange(len(g))),*(100*np.percentile(v,[2.5,97.5])))
