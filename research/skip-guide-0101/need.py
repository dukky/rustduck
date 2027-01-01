# need.py : how good must a guess of the change of value be? the true one blurred to a given share explained
import sys; sys.argv=['x','16','value']; import os; os.environ['EP']='0'
src=open('head.py').read(); i=src.index("D,W,n,z,wo,to,fr,h=prep"); exec(src[:i]); D,W,n,z,wo,to,fr,h=prep('a0'); te=D['game']%5==0
exec(src[src.index("def show("):src.index("if mode=='matter'")])
base=target(D,h); raw=((D['cv']-D['dv'])/100).astype(np.float32); R=np.random.RandomState(1); tr=~te&(R.rand(len(te))<.25); v=base.var(); piece=D['pk'].astype(int)*64+D['to'].astype(int)
own=np.load('head_value16.npy') if os.path.exists('head_value16.npy') else base*0
for r2 in (.4,.6,.75,.9,1.):
    a=(r2*base+(1-r2)*base.mean()+R.randn(len(base))*np.sqrt(v*r2*(1-r2))).astype(np.float32)
    cols=lambda s: np.stack([z[s],a[s],a[s]+raw[s],D['n_depth'][s]],1)
    g=G(max_leaf_nodes=31,max_iter=150,learning_rate=.08,min_samples_leaf=300).fit(cols(tr),D['truth'][tr]); p=g.predict_proba(cols(te))[:,1].clip(1e-7,1-1e-7); z2=np.zeros(len(te)); z2[te]=np.log(p/(1-p)); show(f'explained {r2}',D,z2,wo,W,te)
