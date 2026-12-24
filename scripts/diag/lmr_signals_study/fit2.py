from policy import *
import warnings,os; warnings.filterwarnings('ignore')
from sklearn.linear_model import PoissonRegressor
from sklearn.ensemble import HistGradientBoostingClassifier as HC, HistGradientBoostingRegressor as HR
PRICE.update(all=1.,cut=1.,pv=1.1)
tr=[prep(p) for p in ('data/a','data2/a') if glob.glob(p+'.*')]
for i,x in enumerate(tr): x['src']=i
e=prep('data3/a',True); e['src']=3
print('train rows',[len(x) for x in tr],'games',[x.game.nunique() for x in tr],'events',[int(x.hi.sum()) for x in tr],'| arms set',len(e),e.game.nunique(),int(e.hi.sum()))
def F(d):
    c=lambda x,a,b:x.clip(a,b)
    f={}
    x=d.child-d.alpha; f['child<0']=c(x,-400,0)/100; f['child>0']=c(x,0,150)/100
    y=d.se-d.alpha; f['static<0']=c(y,-400,0)/100; f['static>0']=c(y,0,200)/100
    f['cut']=d.cut; f['pv']=d.pv; f['waspv']=((d.ttpv==1)&(d.pv==0))*1.; f['improving']=d.improving; f['check']=d.check
    f['exempt']=d.exempt; f['hist+']=c(d['hist'],0,16384)/16384; f['hist-']=c(d['hist'],-16384,0)/16384
    f['nohash']=(d.ttkind==0)*1.; f['hashtact']=(d.ttkind==2)*1.; f['ttupper']=(d.ttb==3)*1.
    f['see<0']=(d.see<3)*1.; f['see<-3']=(d.see<1)*1.
    f['c_none']=(d.cb==0)*1.; good=(d.cb!=0)&(d.cb!=2)&(d.cs>d.alpha); f['c_good']=good*1.; f['c_bad']=((d.cb==2)&(d.cs<=d.alpha)|(d.cb==1)&(d.cs<=d.alpha))*1.
    f['c_goodshallow']=(good&(d.cd<d.depth-4))*1.
    f['slow']=(d.slow>0)*1.; f['research']=(d.research>0)*1.; f['latecost']=c(d.l_late,0,12); f['raised']=d.raised
    f['corr']=c((d.corr_se-d.raw_se),-100,100)/100; f['escape']=((d.from_att==1)&(d.to_att==0))*1.; f['oppworse']=(d.opp_worse>0)*1.
    return pd.DataFrame(f).astype(float)
def basef(d):
    b={f'd{v}':(d.depth.clip(3,16)==v)*1. for v in range(3,17)}
    l=np.log(d.idx); b['lm']=l; b['lm2']=l*l; b['lmd']=l*np.log(d.depth); return pd.DataFrame(b).astype(float)
cols_all=list(F(tr[0].iloc[:5]).columns)
def fitlin(ds,cols,events=1.0):
    X=pd.concat([pd.concat([basef(x),F(x)[cols]],axis=1) for x in ds]); y=np.concatenate([x.hi for x in ds]); n=np.concatenate([x.f_n.clip(1,3000) for x in ds])
    rng=np.random.default_rng(0); k=(y==1)|(rng.random(len(y))<0.15); sw=np.where(y[k]==1,1,1/.15)
    risk=LogisticRegression(C=1.0,max_iter=1500,fit_intercept=False).fit(X[k],y[k],sample_weight=sw).coef_[0]
    k=rng.random(len(y))<0.4
    cost=PoissonRegressor(alpha=1e-4,max_iter=800,fit_intercept=False).fit(X[k],n[k]).coef_
    return risk,cost,list(X.columns)
def cellmean(d,v,wt):
    key=d.depth.clip(3,20).astype(int)*100+np.minimum(np.log2(d.idx)*2,11).astype(int)
    t=pd.DataFrame(dict(k=key.values,v=v*wt,w=wt)).groupby('k').sum(); return key.map(t.v/t.w).values
if __name__=='__main__':
    S,N,cap,ok=replay(e); ok&=((e.f_s>0)|(e.id%16==0)).values
    d=e[ok].reset_index(drop=True); S,N,cap=S[ok],N[ok],cap[ok]; wt=d.w.values*np.where(S[:,0]>0,1,16.)
    hi=ev=S[:,0]>0; raw=d.raw.values
    exec(open('fit1.py').read().split("print('rows with all arms'")[1].join(["print('rows with all arms'",""]).split("rep('history ply at random'")[0])
    b=score(d,S,N,cap,raw,wt)
    risk,cost,cn=fitlin(tr,cols_all)
    nb=len(cn)-len(cols_all)
    t=pd.DataFrame(dict(risk=risk[nb:],cost=cost[nb:]),index=cols_all); t['net']=t.cost-t.risk; print(t.round(2).to_string())
    base=cellmean(d,raw,wt)
    fd=F(d)
    L=(fd.values*(t.net.values)).sum(1)
    Lr=(fd.values*(-t.risk.values)).sum(1); Lc=(fd.values*(t.cost.values)).sum(1)
    rep('table by depth and move only',base)
    for nm,l in (('risk and cost',L),('risk only',Lr),('cost only',Lc)):
        l=l-cellmean(d,l,wt)
        for K in (0.25,0.5,1,1.5): rep(f'{nm}, {K} ply per nat',base+K*1024*l)
    # keep today's formula and add
    l=L-cellmean(d,L,wt)
    # ceiling: boosted trees on every signal
    allf=['depth','idx']+[x for v in G.values() for x in v if x!='hpos']
    X=pd.concat([x[allf] for x in tr]); y=np.concatenate([x.hi for x in tr]); n=np.concatenate([x.f_n.clip(1,3000) for x in tr])
    rng=np.random.default_rng(0); k=(y==1)|(rng.random(len(y))<0.15); sw=np.where(y[k]==1,1,1/.15)
    mr=HC(max_leaf_nodes=10,learning_rate=.05,max_iter=200,min_samples_leaf=300,l2_regularization=20,early_stopping=False).fit(X[k],y[k],sample_weight=sw)
    mc=HR(loss='poisson',max_leaf_nodes=16,learning_rate=.08,max_iter=150,min_samples_leaf=300,early_stopping=False).fit(X[k],n[k],sample_weight=sw)
    pr=mr.predict_proba(d[allf])[:,1].clip(1e-6,1); l=np.log(mc.predict(d[allf]))-np.log(pr); l=l-cellmean(d,l,wt)
    for K in (0.5,1,1.5,2): rep(f'trees on all signals, {K} ply per nat',base+K*1024*l)
