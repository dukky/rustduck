# fit.py : from log.* makes prior.txt (today's knowledge as log odds, order tables, weights of the real signals) and prints how well each kind of knowledge foretells "this move matters"
import numpy as np, sys
from sklearn.ensemble import HistGradientBoostingClassifier as G
from sklearn.metrics import roc_auc_score as auc, log_loss as ll
from array import array
R=array('f');Q=array('f')
for w in range(4):
    games=open(f'dec.{w}.roots').read().split(); cur=None
    for l in open(f'dec.{w}'):
        t=l.split()
        if t[0]=='+':
            if cur and len(t)==13: R.extend(cur); R.extend(map(float,t[1:]))
            cur=None
        else:
            r=int(t[0])-1; cur=None
            if r>=len(games) or len(t)!=9 or r%3: continue  # a third of the positions: the memory of the server
            x=[float(games[r])]; x+=map(float,t[1:])
            if t[1]=='0' and t[7]=='0' and t[8]=='0' and t[5]=='1': Q.extend(x)
            else: cur=x
R=np.frombuffer(R,np.float32).reshape(-1,21);Q=np.frombuffer(Q,np.float32).reshape(-1,9); print('moves',len(R),'capture decisions',len(Q))
# columns: 0 game 1 depth 2 bucket 3 idx 4 truth 5 nodehigh 6 evalafter 7 qafter 8 small | 9 class 10 kind 11 margin 12 hist 13 cont 14 cap 15 imp 16 ttpv 17 chk 18 ttdepth 19 gives 20 men
g=R[:,0].astype(int); te=g%2==1; y=R[:,4]
lo=lambda p:np.log(p/(1-p)); sg=lambda z:1/(1+np.exp(-z))
def cells(b):
    b=b.astype(int); k=b%3; b=b//3; m=b%8; b=b//8; c=b%7; b=b//7; return np.stack([b//9,b%9,c,m,k],1)
def model(X,y,tr): return G(max_iter=200,learning_rate=.08,max_leaf_nodes=31,min_samples_leaf=100,l2_regularization=1).fit(X[tr],y[tr])
def both(X): # out of sample on both halves (split by game)
    p=np.zeros(len(y))
    for a in (te,~te): p[a]=np.clip(model(X,y,~a).predict_proba(X[a])[:,1],1e-4,1-1e-4)
    return p
T=both(cells(R[:,2]))
node=[1,3,9,10,11,12,13,14,15,16,17,18,19,20]
K={'table':T,'all known at the node':both(R[:,node]),'+ net after the move':both(R[:,node+[6]]),'+ quiescence after':both(R[:,node+[6,7]]),'+ small search after':both(R[:,node+[6,7,8]])}
rng=np.random.default_rng(1); z=rng.standard_normal(len(y)); D=[0,.25,.5,.75,1,1.25,1.5,2,2.5,3,4]
base=(R[:,10]<2)&(R[:,17]==0)&(R[:,3]>=1)
for nm,s in (('null window, not in check, second move on',base),('same, depth 3 and more',base&(R[:,1]>=3)),('same, depth 5 and more',base&(R[:,1]>=5)),('first moves',(R[:,10]<2)&(R[:,3]==0))):
    print(f'-- {nm}: {s.sum()} moves, {100*y[s].mean():.2f}% matter')
    L=[]
    for d in D:
        q=sg(lo(T[s])+d*((2*y[s]-1)*d/2+z[s])); L.append(ll(y[s],np.clip(q,1e-6,1-1e-6))); print(f"   d'={d:<5} auc {auc(y[s],q):.3f} loss {L[-1]:.4f}")
    for k,p in K.items():
        l=ll(y[s],p[s]); d=np.interp(-l,[-x for x in L],D); 
        # interval by game
        u=np.unique(g[s]); e=-(y[s]*np.log(p[s])+(1-y[s])*np.log(1-p[s])); idx=np.searchsorted(u,g[s]); S=np.bincount(idx,e);N=np.bincount(idx); B=[]
        for _ in range(200):
            j=rng.integers(0,len(u),len(u)); B.append(np.interp(-S[j].sum()/N[j].sum(),[-x for x in L],D))
        print(f"   {k:24s} auc {auc(y[s],p[s]):.3f} loss {l:.4f} equals d' {d:.2f} [{np.quantile(B,.025):.2f}, {np.quantile(B,.975):.2f}]")
with open('prior.txt','w') as o:
    m=model(cells(R[:,2]),y,np.ones(len(y),bool)); b=np.arange(9*9*7*8*3); p=np.clip(m.predict_proba(cells(b))[:,1],1e-3,.999)
    if len(Q):
        mq=model(cells(Q[:,2]),Q[:,4],np.ones(len(Q),bool)); c=cells(b); z0=c[:,0]==0; p[z0]=np.clip(mq.predict_proba(c[z0])[:,1],1e-3,.999)
    for i in b: o.write(f'P {i} {lo(p[i]):.3f}\n')
    for tag,X,sel in (('O',R,(R[:,5]==1)&(R[:,10]<2)),('Q',Q,np.ones(len(Q),bool))):
        last=9
        for i in range(64):
            s=sel&(X[:,3]==i) if i<20 else sel&(X[:,3]>=20)
            v=lo(np.clip((X[s,4].sum()+.5)/(s.sum()+2),1e-3,.999)) if s.sum()>20 else last
            last=min(last-.01,v); o.write(f'{tag} {i} {last:.3f}\n')
    s=base
    for tag,c in (('S1',7),('S2',8)):
        e=np.unique(np.quantile(R[s,c],np.linspace(0,1,33)))
        for a,b_ in zip(e,e[1:]):
            i=s&(R[:,c]>=a)&(R[:,c]<=b_); t=lo(T[i]); tgt=(y[i].sum()+.25)/(i.sum()+.5); l_,h=-12.,12.
            for _ in range(40):
                mid=(l_+h)/2; l_,h=(mid,h) if sg(t+mid).mean()<tgt else (l_,mid)
            o.write(f'{tag} {np.median(R[i,c]):.1f} {mid:.3f}\n')
