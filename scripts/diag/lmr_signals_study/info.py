from feat import *
from sklearn.ensemble import HistGradientBoostingClassifier as H
from joblib import Parallel, delayed
import sys
p,label,cond=sys.argv[1],sys.argv[2],sys.argv[3]=='low'
d=prep(p)
if cond: d=d[d.rh==0]
rng=np.random.default_rng(1)
keep=(d[label]==1)|(rng.random(len(d))<0.08); d=d[keep].copy(); d['sw']=np.where(d[label]==1,1,12.5)
games=d.game.unique(); rng.shuffle(games); fold={g:i%4 for i,g in enumerate(games)}; f=d.game.map(fold).values
y=d[label].values; sw=d.sw.values; ne=y.sum()
base=['depth','idx']; allf=base+[x for v in G.values() for x in v if x!='hpos']
def ll(cols):
    pr=np.zeros(len(d))
    for k in range(4):
        tr=f!=k
        m=H(max_leaf_nodes=8,learning_rate=0.06,max_iter=120,min_samples_leaf=300,l2_regularization=20,early_stopping=False,max_bins=64)
        X=d[cols].values
        m.fit(X[tr],y[tr],sample_weight=sw[tr]); pr[~tr]=m.predict_proba(X[~tr])[:,1]
    pr=pr.clip(1e-6,1-1e-6)
    l=-(y*np.log(pr)+(1-y)*np.log(1-pr))*sw
    return l
def boot(a,b):   # gain per event in nats with a by-game standard error
    x=pd.Series(a-b).groupby(d.game.values).sum(); n=pd.Series(y).groupby(d.game.values).sum()
    g=x.sum()/n.sum(); se=np.sqrt((((x-g*n)**2).sum()))/n.sum(); return g,se
null=np.full(len(d),0.); q=(y*sw).sum()/sw.sum(); null=-(y*np.log(q)+(1-y)*np.log(1-q))*sw
jobs=[base,allf]+[base+v for v in G.values()]+[[c for c in allf if c not in v] for v in G.values()]
res=Parallel(n_jobs=int(sys.argv[4]) if len(sys.argv)>4 else 1)(delayed(ll)(j) for j in jobs)
b,a=res[0],res[1]
print(p,label,'after reduced fail low' if cond else 'all reduced','rows',len(d),'events',ne,'games',len(games))
print('null->depth,move number %.3f+-%.3f ; ->all %.3f+-%.3f nats per event; null loss %.3f'%(*boot(null,b),*boot(null,a),null.sum()/ne))
rows=[]
for i,(n,v) in enumerate(G.items()):
    rows.append((n,*boot(b,res[2+i]),*boot(res[2+len(G)+i],a)))
t=pd.DataFrame(rows,columns=['signal','alone','se','on_top','se2']).sort_values('alone',ascending=False)
print(t.round(3).to_string(index=False))
