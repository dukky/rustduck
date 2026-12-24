from held import *
from sklearn.ensemble import HistGradientBoostingClassifier as HC, HistGradientBoostingRegressor as HR
from sklearn.neural_network import MLPRegressor
import pickle
def inp(d,sets=None):
    c=lambda x,a,b:np.clip(np.asarray(x,float),a,b); al=d.alpha
    f={'ln d':np.log(d.depth)/2,'ln m':np.log(d.idx)/2,'child':c(d.child-al,-300,200)/100,'static':c(d.se-al,-300,200)/100,
     'cut':d.cut,'pv':d.pv,'waspv':((d.ttpv==1)&(d.pv==0)),'improving':d.improving,'check':d.check,'hist':c(d['hist'],-16384,16384)/8192,
     'hash none':d.ttkind==0,'hash capture':d.ttkind==2,'best':c(d.best-al,-200,0)/100,
     'see<0':d.see<3,'see<-3':d.see<1,'ct low':(d.cb>0)&(d.cs<=al),'ct high':(d.cb>0)&(d.cb!=2)&(d.cs>al),'ct margin':np.where(d.cb>0,c(d.cs-al,-200,200)/100,0),'slow':d.slow>0,'corr':c(d.corr_se-d.raw_se,-80,80)/40}
    return pd.DataFrame(f).astype(float)
FREE=['ln d','ln m','child','static','cut','pv','waspv','improving','check','hist','hash none','hash capture','best']
if __name__=='__main__':
    allf=['depth','idx']+[x for v in G.values() for x in v if x!='hpos']
    tr=[prep('data/a'),prep('data2/a')]; s=Set('data3/a'); 
    X=pd.concat([x[allf] for x in tr]); y=np.concatenate([x.hi for x in tr]); n=np.concatenate([x.f_n.clip(1,3000) for x in tr])
    # the development games of the arms set train too
    dv=prep('data3/a'); dv=dv[(dv.game<3008)|((dv.game>=4000)&(dv.game<4006))]; X=pd.concat([X,dv[allf]]); y=np.r_[y,dv.hi]; n=np.r_[n,dv.f_n.clip(1,3000)]
    I=pd.concat([inp(x) for x in tr+[dv]]); print('train',len(y),y.sum())
    rng=np.random.default_rng(0); k=(y==1)|(rng.random(len(y))<0.1); sw=np.where(y[k]==1,1,10.)
    mr=HC(max_leaf_nodes=10,learning_rate=.05,max_iter=250,min_samples_leaf=300,l2_regularization=20,early_stopping=False).fit(X[k],y[k],sample_weight=sw)
    mc=HR(loss='poisson',max_leaf_nodes=16,learning_rate=.08,max_iter=150,min_samples_leaf=300,early_stopping=False).fit(X[k],n[k],sample_weight=sw)
    L=lambda Z:np.log(mc.predict(Z).clip(1))-np.log(mr.predict_proba(Z)[:,1].clip(1e-6,1))
    q=rng.random(len(y))<0.25; t=L(X[q]); 
    a=~devmask(s); n0,q0=s.nm(s.raw,a); cell=s.raw-s.center(s.raw); J=inp(s.d)
    def show(t,v,K):
        r=cell+K*1024*s.center(v); q,o=s.equal(r,a,n0); print('%-40s K %.1f misses at equal nodes %+.1f%%'%(t,K,100*(q/q0-1)),flush=True)
    for K in (1,2): show('trees',L(s.d[allf]),K)
    out={}
    for nm,cols,h in (('all inputs',list(J.columns),16),('free inputs',FREE,16),('all inputs',list(J.columns),8),('free inputs',FREE,8)):
        m=MLPRegressor(hidden_layer_sizes=(h,),activation='relu',max_iter=40,batch_size=2000,learning_rate_init=3e-3,random_state=1,alpha=1e-4).fit(I[q][cols],t)
        p=m.predict(J[cols]); print(nm,h,'fit to trees R2 %.3f'%m.score(I[q][cols],t))
        for K in (1,2): show(f'net {h}, {nm}',p,K)
        out[(nm,h)]=(cols,m)
    pickle.dump(out,open('mlp.pkl','wb'))
