# final scoring: errors are clipped once, before any control; anaA2 clips again after the control and is superseded
exec(open('anaA.py').read().replace("LAMS=10.**np.arange(-1,5.1,.5)","LAMS=10.**np.arange(-.5,4.6,.5)"))
NF=2
def halves(i,lev,seed=0):
    g=np.unique(key[i,lev],return_inverse=True)[1]; n=np.bincount(g); o=np.random.default_rng(seed).permutation(len(n)); o=o[np.argsort(-n[o],kind='stable')]; h=np.zeros(len(n),int); t=np.zeros(NF)
    for x in o: a=int(t.argmin()); h[x]=a; t[a]+=n[x]
    return h[g],np.ones(len(i),bool)
_k=kern
def kern(form,a,b,sa,sb,Xa,Xb,S=None):
    if form=='tempo': return np.ones((len(a),len(b)))
    if form=='mix': return _k('all',a,b,sa,sb,Xa,Xb)+_k('near',a,b,sa,sb,Xa,Xb)+1.
    return _k(form,a,b,sa,sb,Xa,Xb,S)
def one(a):
    j,form,lev,seed,sub,S=a; i=ix[j]; h,_=halves(i,lev,seed); out=np.zeros((len(i),len(LAMS)),np.float32); t=T[i]; X=dense(P[i]); full=key[i,3]
    for d in range(NF):
        te=np.where(h==d)[0]; tr=np.where((h!=d)&~np.isin(full,full[te]))[0]
        if len(tr)<5 or len(te)<1: continue
        K=kern(form,i[tr],i[tr],s[i[tr]],s[i[tr]],X[tr],X[tr]).astype(float); w,Q=np.linalg.eigh(K); y=Q.T@t[tr]
        out[te]=(kern(form,i[te],i[tr],s[i[te]],s[i[tr]],X[te],X[tr])@Q)@(y[:,None]/(np.maximum(w,0)[:,None]+LAMS[None]))
    return out
def go(name,form,lev=2):
    with Pool(NP) as pool: p,l=run(form,pool,lev=lev)
    rep(f'{name}: {form} ({l:g})',ctl+p,ctl); return p
def rep(name,p,m=None):
    g=np.ones(len(v),bool) if m is None else m
    print('  %-52s %+6.1f [%+.1f, %+.1f]'%(name,*boot(bysum(T*T-(T-p)**2,g),bysum(D0,g))),flush=True)
def go(name,form,lev=2):
    with Pool(NP) as pool: p,l=run(form,pool,lev=lev)
    rep(f'{name}: {form} ({l:g})',p); return p
if __name__=='__main__':
    Y=C(v-corr); g=glob_fit(Y); print(len(v),R,'target clipped once, before every control')
    T=C(v-raw); rep('control: correction history',np.zeros(len(v))+0) if 0 else None
    print('  control: correction history + global removes %.1f, history alone %.1f'%(100-100*((Y-g)**2).sum()/D0.sum(),100-100*(Y**2).sum()/D0.sum()))
    T=Y-g; T0=T.copy(); rep('old target would have shown a second global pass',np.zeros(len(v))); rep('second global pass (must be about 0)',glob_fit(T))
    T=C(v-raw-(corr-raw+g)); rep('  same on the wrongly re-clipped target',glob_fit(T)); T=T0.copy()
    p=go('everything, third-move split','mix'); 
    gone=np.array([men[i].max() for i in ix])[r]-men; quiet=(cap==0)&(abs(q-raw)<=20)
    for a,b in((3,5),(6,8),(9,12),(13,17),(18,99)): rep(f'  ply {a}-{b}',p,(ply>=a)&(ply<=b))
    for a,b in((0,0),(1,2),(3,4),(5,99)): rep(f'  men gone {a}-{b}',p,(gone>=a)&(gone<=b))
    rep('  quiet nodes',p,quiet); 
    go('everything, first-move split','mix',0); go('side to move','tempo'); go('last layers','last'); go('piece-square','psq'); go('flattering: random split','mix',3)
    rg=np.random.default_rng(4); T=T0*rg.choice([-1.,1.],len(v)); go('MUST SAY NO, random signs','mix')
    pl=np.concatenate([(dense(P[ix[j]])@np.random.default_rng(j).normal(0,12,768))*s[ix[j]] for j in range(R)])[np.argsort(np.concatenate(ix))]
    T=T0+pl; pq=run('mix',Pool(NP))[0]; print('  planted: found beyond %.1f, known exactly %.1f'%(100*((T**2).sum()-((T-pq)**2).sum())/D0.sum(),100*(T**2-T0**2).sum()/D0.sum()))
    print('A5DONE')
