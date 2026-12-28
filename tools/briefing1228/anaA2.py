exec(open('anaA.py').read())
if __name__=='__main__':
    ca=corr-raw; quiet=(cap==0)&(abs(q-raw)<=20)
    print('rms static error %.1f, label moved from an eighth of the nodes rms %.1f, quiet share %.2f'%(D0.mean()**.5,(C(v-early)**2).mean()**.5,quiet.mean()))
    print('CONTROLS: % of squared raw static error removed'); rep('correction history as applied',ca)
    g=glob_fit(C(v-corr)); ctl=ca+g; rep('correction history + one global briefing',ctl); g0=glob_fit(C(v-raw)); rep('global alone',g0)
    T=C(v-raw-ctl); LW=100.
    with Pool(NP) as pool: w=np.array(pool.map(wvec,range(R),chunksize=2))
    ap=lambda W_: np.concatenate([(dense(P[ix[j]])/np.sqrt(32)@W_[j][:768]+W_[j][768])*s[ix[j]] for j in range(R)])[np.argsort(np.concatenate(ix))]
    def scaled(p):
        o=np.zeros(len(v))
        for f in range(5): a=fold[r]!=f; o[~a]=p[~a]*max(0,(p[a]@T[a])/(p[a]@p[a]))
        return o
    first=np.array([i[np.argmax(men[i]*1000-ply[i])] for i in ix]); X=dense(P[first]); mat=X.reshape(R,12,64).sum(2); kg=np.array([[P[i][(P[i]//64)==5][0]%64,P[i][(P[i]//64)==11][0]%64] for i in first]); 
    dist=np.abs(mat[:,None]-mat[None]).sum(2)*1.+sum((np.abs(kg[:,None,c]%8-kg[None,:,c]%8)+np.abs(kg[:,None,c]//8-kg[None,:,c]//8))/2. for c in(0,1))
    dist[fold[:,None]==fold[None]]=1e9; nn=np.argsort(dist,1)[:,:8]; look=scaled(ap(np.array([w[n].mean(0) for n in nn]))); oth=ap(w[np.random.default_rng(3).permutation(R)]); 
    rep('briefing of another root, beyond controls',ctl+oth,ctl); rep('  same, best shrinkage',ctl+scaled(oth),ctl); rep('briefing by material and kings, beyond controls',ctl+look,ctl)
    rep('BEST CONTROL (all three)',ctl+look); ctl=ctl+look; T=C(v-raw-ctl)
    # learned prior: covariance of the other folds' briefings, shrunk to its diagonal
    S={}
    for f in range(5):
        A=w[fold!=f][:,:768]; A=A-A.mean(0); V=(A.T@A)/len(A); V=.7*V+.3*np.diag(np.diag(V))+np.eye(768)*np.diag(V).mean()*.02; V*=768/np.trace(V); S[f]=np.linalg.cholesky(V).astype(np.float32)/np.sqrt(32)
    with Pool(NP) as pool:
        print('BRIEFING OF THE ROOT ITSELF, beyond the best control (held-out third-move subtrees)'); B={}
        for f in('const','scale','psq','psqL','last','all','near'):
            p,l=run(f,pool,S=S if f=='psqL' else None); B[f]=p; rep(f'{f} (shrinkage {l:g})',ctl+p,ctl)
        best=max(B,key=lambda f:-np.nanmean(C(v-raw-ctl-B[f])**2)); print('best form',best); S0=S if best=='psqL' else None; p=B[best]
        print('split'); 
        for lev,n in((0,'first move'),(1,'second move')): rep(f'held out by {n}',ctl+run(best,pool,lev=lev,S=S0)[0],ctl)
        print('training share'); 
        for x in(.125,.25,.5): rep(f'{x}',ctl+run(best,pool,sub=x,S=S0)[0],ctl)
        for f in('const','psq','psqL'):
            tt=T; T=C(v-raw); 
            with Pool(NP) as p2: rep(f'{f} alone on the raw net, no controls',run(f,p2,S=S if f=='psqL' else None)[0])
            T=tt
        print('by distance from the root, beyond control'); 
        for a,b in((3,5),(6,8),(9,12),(13,17),(18,25),(26,99)): rep(f'ply {a}-{b} ({np.mean((ply>=a)&(ply<=b))*100:.0f}%)',ctl+p,ctl,(ply>=a)&(ply<=b))
        gone=np.array([men[i].max() for i in ix])[r]-men
        for a,b in((0,0),(1,1),(2,2),(3,4),(5,99)): rep(f'men exchanged {a}-{b} ({np.mean((gone>=a)&(gone<=b))*100:.0f}%)',ctl+p,ctl,(gone>=a)&(gone<=b))
        rep('quiet nodes only',ctl+p,ctl,quiet); rep('remaining depth 3 or more',ctl+p,ctl,dep>=3); rep('quiescence nodes',ctl+p,ctl,dep==0)
        mr=np.array([men[i].max() for i in ix])[r]
        for a,b in((3,14),(15,24),(25,32)): rep(f'men at root {a}-{b}',ctl+p,ctl,(mr>=a)&(mr<=b))
        print('MUST SAY NO: targets shuffled inside each root'); tt=T; T=tt.copy(); rg=np.random.default_rng(9); vv=v
        for i in ix: T[i]=tt[i][rg.permutation(len(i))]
        v=raw+ctl+T
        with Pool(NP) as p2: rep('shuffled',ctl+run(best,p2,S=S0)[0],ctl)
        print('MUST FIND: a planted briefing of sd 6 points a piece-square'); pl=np.concatenate([(dense(P[ix[j]])@np.random.default_rng(j).normal(0,6,768))*s[ix[j]] for j in range(R)])[np.argsort(np.concatenate(ix))]
        print('   planted rms %.1f'%pl.std()); v=vv+pl; T=C(v-raw-ctl); D0=C(v-raw)**2
        with Pool(NP) as p2: rep('planted',ctl+run(best,p2,S=S0)[0],ctl)
        rep('planted, known exactly',ctl+pl,ctl)
    print('ANADONE')
