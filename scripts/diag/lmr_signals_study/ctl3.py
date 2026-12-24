from held import *
from sklearn.ensemble import HistGradientBoostingClassifier as HC, HistGradientBoostingRegressor as HR
s=Set('data3/a'); a=~devmask(s); n0,q0=s.nm(s.raw,a)
order=np.argsort(s.key,kind='stable'); kk=s.key[order]; starts=np.searchsorted(kk,np.arange(kk.max()+2))
def draw(v,seed):
    r=np.random.default_rng(seed); out=np.empty(len(v))
    for c in range(len(starts)-1):
        ix=order[starts[c]:starts[c+1]]
        if len(ix): out[ix]=v[r.choice(ix,len(ix),p=s.wt[ix]/s.wt[ix].sum())]
    return out
def show(t,f,n=1,m=a):
    n0,q0=s.nm(s.raw,m); qs=[]
    for k in range(n):
        q,o=s.equal(f(k),m,n0); qs.append(100*(q/q0-1))
    print('%-50s misses at equal nodes %+.1f%% (%s)'%(t,np.mean(qs),' '.join('%+.0f'%x for x in qs)),flush=True)
C=s.center; cell=s.raw-C(s.raw); mar=sum(v*1024*s.f[x] for x,v in FIN[2][1].items())
show('today, its terms redrawn in the cell',lambda k:cell+draw(C(s.raw),k),8)
for t in TODAY: show('  only '+t+' redrawn',lambda k:s.raw-C(s.f[t])*TODAY[t]+draw(C(s.f[t])*TODAY[t],k),5)
show('margins',lambda k:cell+C(mar)); show('margins, redrawn in the cell',lambda k:cell+draw(C(mar),k),8)
for q in (.25,.5,2): show(f'margins x{q}',lambda k:cell+q*C(mar)); show(f'margins x{q}, redrawn',lambda k:cell+q*draw(C(mar),k),5)
# trees: ceiling with its own null
allf=['depth','idx']+[x for v in G.values() for x in v if x!='hpos']
tr=[prep('data/a'),prep('data2/a')]; X=pd.concat([x[allf] for x in tr]); y=np.concatenate([x.hi for x in tr]); n=np.concatenate([x.f_n.clip(1,3000) for x in tr])
rng=np.random.default_rng(0); k=(y==1)|(rng.random(len(y))<0.1); sw=np.where(y[k]==1,1,10.)
mr=HC(max_leaf_nodes=10,learning_rate=.05,max_iter=200,min_samples_leaf=300,l2_regularization=20,early_stopping=False).fit(X[k],y[k],sample_weight=sw)
mc=HR(loss='poisson',max_leaf_nodes=16,learning_rate=.08,max_iter=150,min_samples_leaf=300,early_stopping=False).fit(X[k],n[k],sample_weight=sw)
lr=-np.log(mr.predict_proba(s.d[allf])[:,1].clip(1e-6,1)); lc=np.log(mc.predict(s.d[allf]).clip(1))
print('correlation of log risk and log cost, weighted: %.2f; within the cell %.2f'%tuple((lambda x,y:np.average((x-np.average(x,weights=s.wt))*(y-np.average(y,weights=s.wt)),weights=s.wt)/np.sqrt(np.average((x-np.average(x,weights=s.wt))**2,weights=s.wt)*np.average((y-np.average(y,weights=s.wt))**2,weights=s.wt)))(x,y) for x,y in ((-lr,lc),(C(-lr),C(lc)))))
for K in (.5,1,2):
    v=K*1024*C(lr+lc); show(f'trees on every signal, {K} ply per nat (sd {np.sqrt(np.average(v**2,weights=s.wt))/1024:.2f})',lambda k:cell+v); show('  redrawn in the cell',lambda k:cell+draw(v,k),5)
for K in (.5,1): 
    v=K*1024*C(lr); show(f'risk only {K}',lambda k:cell+v); show('  redrawn',lambda k:cell+draw(v,k),5)
np.savez('trees.npz',lr=lr,lc=lc)
