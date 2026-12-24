from mlp import *
allf=['depth','idx']+[x for v in G.values() for x in v if x!='hpos']
tr=[prep('data/a'),prep('data2/a')]; dv=prep('data3/a'); held=dv[~((dv.game<3008)|((dv.game>=4000)&(dv.game<4006)))]; dv=dv.drop(held.index); tr.append(dv)
X=pd.concat([x[allf] for x in tr]); y=np.concatenate([x.hi for x in tr]); n=np.concatenate([x.f_n.clip(1,3000) for x in tr])
I=pd.concat([inp(x) for x in tr]).drop(columns='slow'); rng=np.random.default_rng(0); k=(y==1)|(rng.random(len(y))<0.1); sw=np.where(y[k]==1,1,10.)
mr=HC(max_leaf_nodes=10,learning_rate=.05,max_iter=250,min_samples_leaf=300,l2_regularization=20,early_stopping=False).fit(X[k],y[k],sample_weight=sw)
mc=HR(loss='poisson',max_leaf_nodes=16,learning_rate=.08,max_iter=150,min_samples_leaf=300,early_stopping=False).fit(X[k],n[k],sample_weight=sw)
L=lambda Z:np.log(mc.predict(Z).clip(1))-np.log(mr.predict_proba(Z)[:,1].clip(1e-6,1))
q=rng.random(len(y))<0.4; t=L(X[q]); cols=list(I.columns); print(cols)
s=Set('data3/a'); m1=Set('data3/m'); dev=devmask(s)
def show(nm,rr,ss,a):
    n0,q0=ss.nm(ss.raw,a); q_,o=ss.equal(rr,a,n0); n_,m_=ss.nm(rr,a); print('  %-9s as is nodes %+.1f%% misses %+.1f%% | equal nodes %+.1f%%'%(nm,100*(n_/n0-1),100*(m_/q0-1),100*(q_/q0-1)),flush=True)
out=[]
for h in (8,12):
    for seed in (1,2,3):
        m=MLPRegressor(hidden_layer_sizes=(h,),activation='relu',max_iter=40,batch_size=2000,learning_rate_init=3e-3,random_state=seed,alpha=1e-4).fit(I[q][cols],t)
        print('hidden',h,'seed',seed,'R2 %.3f'%m.score(I[q][cols],t))
        for K in (1,2):
            p=K*1024*m.predict(inp(s.d)[cols]); co=smooth(s,s.raw-p,dev); base=lin(s)@co+p; n0,_=s.nm(s.raw,dev); o=s.equal(base,dev,n0)[1]; co=co.copy(); co[0]+=o
            f=lambda ss:lin(ss)@co+K*1024*m.predict(inp(ss.d)[cols])
            print(' K',K,np.round(co)); show('dev',f(s),s,dev); show('held-out',f(s),s,~dev); show('1M',f(m1),m1,np.ones(len(m1.d),bool)); out.append((h,seed,K,co,cols,m))
pickle.dump(out,open('mlp2.pkl','wb'))
