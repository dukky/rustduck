import numpy as np, glob, sys, os
os.environ.setdefault('OPENBLAS_NUM_THREADS','1')
import multiprocessing; Pool=multiprocessing.get_context("fork").Pool
pre=sys.argv[1] if len(sys.argv)>1 else 'lines'; NP=int(sys.argv[2]) if len(sys.argv)>2 else 8
PC={c:i for i,c in enumerate('PNBRQKpnbrqk')}
def parse(f):
    b,stm=f.split()[:2]; o=[]; r=56; x=0
    for c in b:
        if c=='/': r-=8; x=0
        elif c.isdigit(): x+=int(c)
        else: o.append(PC[c]*64+r+x); x+=1
    return o+[768]*(32-len(o)),stm=='w'
M=[];P=[];W=[];Z=[];L=[]
for f in sorted(glob.glob(f'{pre}[0-9]*.lab')):
    b=f[:-4]; lab=np.loadtxt(f,ndmin=2); z=np.fromfile(b+'.bin','<f4').reshape(-1,49); tx=open(b+'.txt').read().splitlines()[:len(lab)]; z=z[:len(lab)]
    for l in tx:
        a,fen=l.split('|'); M.append([int(x) for x in a.split()]); p,w=parse(fen); P.append(p); W.append(w)
    Z.append(z); L.append(lab)
M=np.array([[float(x) if i<9 else x%(1<<62) for i,x in enumerate(m)] for m in M],dtype=object)
key=M[:,9:13].astype(np.int64); M=M[:,:9].astype(float); P=np.array(P,np.int16); W=np.array(W); Z=np.concatenate(Z); L=np.concatenate(L)
root,_,seen,raw,corr,ref,ply,dep,men=M.T; e,q,early,v,d,cap,turns=L.T; assert (raw==e).mean()>.999,(raw==e).mean()
ok=(abs(e)<1500)&(abs(v)<1500)&(ply>=3)&((os.environ.get('QUIET')!='1')|((cap==0)&(abs(q-e)<=20))); s=np.where(W,1.,-1.)
sel=lambda *a:[x[ok] for x in a]
root,seen,raw,corr,ref,ply,dep,men,q,early,v,cap,s,P,Z,key=sel(root,seen,raw,corr,ref,ply,dep,men,q,early,v,cap,s,P,Z,key)
u,r=np.unique(root,return_inverse=True); R=len(u); ix=np.split(np.argsort(r,kind='stable'),np.cumsum(np.bincount(r))[:-1]); fold=np.random.default_rng(1).permutation(R)%5
print(f'{len(v)} positions, {R} roots, {np.median([len(i) for i in ix]):.0f} a root; ply median {np.median(ply):.0f}; depth-0 share {np.mean(dep==0):.2f}; men at root quartiles',np.percentile([men[i].max() for i in ix],[25,50,75]))
C=lambda x:np.clip(x,-300,300)
# stm-relative piece-square index for the global net-like briefing
Ps=np.where(P==768,768,np.where(s[:,None]>0,P,((P//64+6)%12)*64+(P%64^56)))
z1=np.clip(Z[:,1:17],-1,2)/1.; z2=np.clip(Z[:,17:49],-.5,1.5); bk=Z[:,0].astype(int); IN=np.c_[z1,z1**2,z2,z2**2].astype(np.float32); IN=(IN-IN.mean(0))/(IN.std(0)+1e-3)/8
def dense(p,n=769):
    X=np.zeros((len(p),n),np.float32); np.add.at(X,(np.arange(len(p))[:,None],p),1); X=X[:,:768]; return X
def glob_fit(tgt):
    out=np.zeros(len(v)); cols=768+8*(IN.shape[1]+1)+2
    def F(i):
        A=np.zeros((len(i),8*(IN.shape[1]+1)),np.float32); w=IN.shape[1]+1
        for b in range(8): m=bk[i]==b; A[m,b*w]=1; A[m,b*w+1:b*w+w]=IN[i][m]*4
        return np.c_[dense(Ps[i]),A,raw[i]/300,(corr-raw)[i]/30].astype(np.float32)
    G=[np.zeros((cols,cols)) for _ in range(5)]; H=[np.zeros(cols) for _ in range(5)]
    for f in range(5):
        a=np.where(fold[r]==f)[0]
        for c in range(0,len(a),50000): X=F(a[c:c+50000]); G[f]+=X.T@X; H[f]+=X.T@tgt[a[c:c+50000]]
    for f in range(5):
        A=sum(G[j] for j in range(5) if j!=f)+300*np.eye(cols); w=np.linalg.solve(A,sum(H[j] for j in range(5) if j!=f)); a=np.where(fold[r]==f)[0]
        for c in range(0,len(a),50000): out[a[c:c+50000]]=F(a[c:c+50000])@w
    return out
LAMS=10.**np.arange(-1,5.1,.5)
def halves(i,lev,seed=0):
    g=np.unique(key[i,lev],return_inverse=True)[1]; n=np.bincount(g); o=np.random.default_rng(seed).permutation(len(n)); o=o[np.argsort(-n[o],kind='stable')]; h=np.zeros(len(n),int); t=[0,0]
    for x in o: a=int(t[1]<t[0]); h[x]=a; t[a]+=n[x]
    h=h[g]; full=key[i,3]; dup=np.isin(full[h==0],full[h==1]); keep=np.ones(len(i),bool); keep[np.where(h==0)[0][dup]]=False
    return h,keep
def kern(form,a,b,sa,sb,Xa,Xb,S=None):
    if form=='const': return sa[:,None]*sb[None]*1.
    if form=='scale': return raw[a][:,None]*raw[b][None]/1e4
    if form=='psq': return (sa[:,None]*sb[None])*(Xa@Xb.T/32+1)
    if form=='psqL': return (sa[:,None]*sb[None])*((Xa@S)@(Xb@S).T+1)
    if form=='last': return (IN[a]@IN[b].T)+(bk[a][:,None]==bk[b][None])*1.
    if form=='all': return (sa[:,None]*sb[None])*(Xa@Xb.T/32+1)+(IN[a]@IN[b].T)/2+raw[a][:,None]*raw[b][None]/1e5
    if form=='near':
        n=Xa.sum(1)[:,None]+Xb.sum(1)[None]-2*(Xa@Xb.T); return (sa[:,None]*sb[None])*np.exp(-n/8)
def one(a):
    'held-out predictions of one root for every shrinkage; both directions'
    j,form,lev,seed,sub,S=a; i=ix[j]; h,keep=halves(i,lev,seed); out=np.zeros((len(i),len(LAMS)),np.float32); t=T[i]; X=dense(P[i]); rg=np.random.default_rng(j)
    for d in (0,1):
        tr=np.where((h==d)&keep)[0]; te=np.where((h!=d))[0]
        if sub<1: tr=rg.choice(tr,max(5,int(len(tr)*sub)),replace=False)
        if len(tr)<5 or len(te)<1: continue
        K=kern(form,i[tr],i[tr],s[i[tr]],s[i[tr]],X[tr],X[tr],S).astype(float); w,Q=np.linalg.eigh(K); k2=kern(form,i[te],i[tr],s[i[te]],s[i[tr]],X[te],X[tr],S)@Q; y=Q.T@t[tr]
        out[te]=k2@(y[:,None]/(np.maximum(w,0)[:,None]+LAMS[None]))
    out[~keep]=np.nan; return out
def run(form,pool,lev=2,seed=0,sub=1.,S=None):
    'predictions with the shrinkage chosen on the other folds of roots'
    O=pool.map(one,[(j,form,lev,seed,sub,None if S is None else S[fold[j]]) for j in range(R)],chunksize=2)
    se=np.array([np.nansum((T[ix[j]][:,None]-O[j])**2,0) for j in range(R)]); p=np.zeros(len(v)); pick=[]
    for f in range(5):
        b=se[fold!=f].sum(0).argmin(); pick.append(LAMS[b])
        for j in np.where(fold==f)[0]: p[ix[j]]=O[j][:,b]
    return p,np.median(pick)
def wvec(j):
    i=ix[j]; X=dense(P[i])*s[i][:,None]; Xc=np.c_[X/np.sqrt(32),s[i]]; K=Xc@Xc.T; return Xc.T@np.linalg.solve(K+LW*np.eye(len(i)),T[i])
def boot(num,den,n=2000):
    g=np.random.default_rng(5).integers(0,R,(n,R)); b=num[g].sum(1)/den[g].sum(1); return 100*num.sum()/den.sum(),*(100*np.percentile(b,[2.5,97.5]))
def bysum(x,m=None): return np.bincount(r,x if m is None else x*m,minlength=R)
D0=C(v-raw)**2
def rep(name,pred,base=None,m=None):
    'share of the squared raw static error removed by pred, or by pred beyond base; pred, base in points added to raw'
    b=np.zeros(len(v)) if base is None else base; g=~np.isnan(pred); g=g if m is None else g&m; p=np.where(g,pred,0)
    print('  %-46s %+6.1f [%+.1f, %+.1f]'%(name,*boot(bysum(C(v-raw-b)**2-C(v-raw-p)**2,g),bysum(D0,g))),flush=True)
