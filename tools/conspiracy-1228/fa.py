import warnings;warnings.filterwarnings('ignore')
import glob,math,sys,numpy as np
from sklearn.linear_model import LogisticRegression
from sklearn.preprocessing import StandardScaler
from sklearn.pipeline import make_pipeline
from sklearn.ensemble import HistGradientBoostingClassifier as H, HistGradientBoostingRegressor as HR
from sklearn.metrics import roc_auc_score as auc
from sklearn.model_selection import cross_val_predict
rng=np.random.default_rng(1)
P=[]
for f in glob.glob('fore.*.txt'):
    r=None
    for l in open(f):
        p=l.split()
        if p[0]=='R': r=dict(id=int(p[1]),full=float(p[2]),nm=int(p[3]),I=[],J={})
        elif p[0]=='I': r['I'].append((int(p[1]),int(p[2]),p[3],float(p[4]),[float(x) for x in p[5:]] if len(p)>8 else None))
        elif p[0]=='G': r['G']=(int(p[1]),p[2] if len(p)>2 else '')
        elif p[0]=='J': r['J'][p[1]]=float(p[3])
        elif p[0]=='E': P.append(r)
P.sort(key=lambda r:r['id'])
def feats(r,k):
    I=r['I']; n,s,m,sh,sig=I[k]
    j=k
    while j>0 and I[j-1][2]==m: j-=1
    late=[x for x in I[:k+1]]
    ch=sum(late[i][2]!=late[i-1][2] for i in range(1,len(late)))
    base=[k-j,math.log(I[j][0]/n+1e-3),ch,sh]
    trend=[s-I[k-1][1],s-I[max(0,k-3)][1],max(x[1] for x in I[max(0,k-3):k+1])-min(x[1] for x in I[max(0,k-3):k+1]),s,abs(s)]
    v=[min(x,5) for x in sig[1:7]]+[math.log(x+1e-9) for x in sig[7:]]
    prev=I[k-1][4]
    w=[math.log(x+1e-9) for x in prev[7:]] if prev and len(prev)>30 else v[6:]
    avg=[(a+b)/2 for a,b in zip(v[6:],w)]
    return base,trend,v+avg,sig[0]
B,T,C,G,y,yl,idx=[],[],[],[],[],[],[]
for r in P:
    ks=[k for k,x in enumerate(r['I']) if x[0]<=100000]
    if not ks or ks[-1]<4: continue
    k=ks[-1]
    if r['I'][k][4] is None or len(r['I'][k][4])<31: continue
    b,t,c,ig=feats(r,k); m=r['I'][k][2]; fin=r['I'][-1][2]
    gap=max(-300,min(600,r['I'][k][1]-r['G'][0]))
    B.append([gap]+b);T.append(t);C.append(c)
    y.append(m!=fin); J=r['J']; yl.append(bool(J) and max(J.values())-J[m]>=.02); idx.append(r['id'])
B,T,C=map(lambda a:np.array(a,float),(B,T,C)); y=np.array(y,int);yl=np.array(yl,int);idx=np.array(idx)
tr=idx%2==0;te=~tr
print('roots',len(y),'change rate',y.mean().round(3),'loss>=2 rate',yl.mean().round(3))
perm=rng.permutation(len(y)); Cs=C[perm]
def models(): return {'log':make_pipeline(StandardScaler(),LogisticRegression(C=.03,max_iter=3000)),
  'gb':H(max_iter=120,learning_rate=.04,max_leaf_nodes=6,min_samples_leaf=40,l2_regularization=5,random_state=0)}
def sq(X): 
    return np.c_[X,np.log1p(np.abs(X))*np.sign(X)]
def pred(X,lab):
    X=sq(X); best=None
    for n,m in models().items():
        a=auc(lab[tr],cross_val_predict(m,X[tr],lab[tr],cv=5,method='predict_proba')[:,1])
        if best is None or a>best[0]: best=(a,n,m)
    return best[2].fit(X[tr],lab[tr]).predict_proba(X[te])[:,1],best[1]
def ci(a,b,lab,n=2000):
    L=lab[te]; d=[]
    for _ in range(n):
        i=rng.integers(0,len(L),len(L)); 
        d.append(auc(L[i],a[i])-(auc(L[i],b[i]) if b is not None else 0))
    c=(auc(L,a)-(auc(L,b) if b is not None else 0))*100
    return '%.1f [%.1f, %.1f]'%(c,*(100*np.percentile(d,[2.5,97.5])))
for name,lab in(('move changes by 1M',y),('loses >= 2 points',yl)):
    pl=np.where(rng.random(len(y))<.7,lab,1-lab)[:,None].astype(float)
    pb,_=pred(B,lab); print('==',name); print('baseline AUC',ci(pb,None,lab),_)
    for n,X in(('conspiracy alone',C),):
        q,_=pred(X,lab); print(n,ci(q,None,lab),_)
    for n,X in(('+conspiracy',np.c_[B,C]),('+shuffled',np.c_[B,Cs]),('+planted',np.c_[B,pl])):
        q,_=pred(X,lab); print(n,'gain',ci(q,pb,lab),_)
    # fair to the idea: only the two signals (best falls, sibling rises) of the variant that does best on the training half
    cv=[]
    for i in range(6,30,2):
        X=sq(np.c_[B,C[:,i:i+2]]); cv.append((auc(lab[tr],cross_val_predict(models()['log'],X[tr],lab[tr],cv=5,method='predict_proba')[:,1]),i))
    i=max(cv)[1]; q,_=pred(np.c_[B,C[:,i:i+2]],lab); print('+best pair',i,'gain',ci(q,pb,lab),_)
    pt,_=pred(np.c_[B,T],lab); print('baseline+trend AUC',ci(pt,None,lab)); q,_=pred(np.c_[B,T,C],lab); print('  +conspiracy gain over it',ci(q,pt,lab),_)
    nm=['n0b','n0s','n4b','n4s','n8b','n8s']+['D%d l%s %s'%(d,l,w) for d in(0,4,8) for l in('0','.1','.3','1') for w in('best','sib')]
    s=[(round(100*auc(lab,C[:,i]),1),nm[i]) for i in range(30)]; print('single AUC',s[:6],'best',sorted(s,key=lambda x:-x[0])[:8])
    print('single baseline',[(n,round(100*auc(lab,B[:,i]),1)) for i,n in enumerate(['gap','iters stable','log stable','changes','share'])])
# stopping rule
rows=[];
for r in P:
    J=r['J']; ks=[k for k,x in enumerate(r['I']) if x[0]<=100000]
    if not ks: continue
    top=max(J.values()) if J else 0; L=lambda m:top-J[m] if J else 0.
    e=L(r['I'][ks[-1]][2])
    for k in ks:
        x=r['I'][k]
        if x[0]<5000 or k<4 or x[4] is None or len(x[4])<31: continue
        if J and x[2] not in J: continue
        b,t,c,ig=feats(r,k); rows.append((r['id'],k==ks[-1],x[0],L(x[2]),L(x[2])-e,[min(ig,300)]+b+[math.log(x[0])],t,c))
I=np.array([r[0] for r in rows]); g=np.array([r[4] for r in rows]); X0=np.array([r[5] for r in rows]); XT=np.array([r[6] for r in rows]); XC=np.array([r[7] for r in rows])
t=I%2==0
nd={r['id']:0 for r in P}
def run(X,seed=0):
    m=HR(max_iter=150,learning_rate=.04,max_leaf_nodes=8,min_samples_leaf=60,random_state=seed).fit(X[t],g[t]); q=m.predict(X)
    per={}
    for i,r in enumerate(rows):
        if r[0]%2: per.setdefault(r[0],[]).append((r[2],r[3],q[i]))
    def at(tau):
        n=[];l=[]
        for v in per.values():
            s=next((x for x in v if x[2]<tau),v[-1]); n.append(100000 if s is v[-1] else s[0]); l.append(s[1])
        return np.array(n),np.array(l)
    lo,hi=-.05,.1
    for _ in range(40):
        mid=(lo+hi)/2
        if at(mid)[0].mean()>50000: lo=mid
        else: hi=mid
    return at(hi)
print('== stopping at a mean of 50k of 100k nodes: loss in points')
res={}
for n,X in(('nodes only',X0[:,-1:]),('baseline',X0),('baseline+trend',np.c_[X0,XT]),('baseline+consp',np.c_[X0,XC]),('base+trend+consp',np.c_[X0,XT,XC])):
    res[n]=run(X); print(n,'nodes',res[n][0].mean().round(),'loss %.3f'%(100*res[n][1].mean()))
def bd(a,b):
    d=100*(res[a][1]-res[b][1]); s=[d[rng.integers(0,len(d),len(d))].mean() for _ in range(2000)]; return '%.3f [%.3f, %.3f]'%(d.mean(),*np.percentile(s,[2.5,97.5]))
print('consp-baseline',bd('baseline+consp','baseline'),' over trend',bd('base+trend+consp','baseline+trend'),' baseline-nodes only',bd('baseline','nodes only'))
