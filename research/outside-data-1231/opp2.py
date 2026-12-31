import pickle,numpy as np
D=pickle.load(open('opp.pkl','rb')); seen=set(); X=[];Y=[];O=[];G=[];P=[]
opps=sorted({d[2] for d in D}); wr={o:np.mean([d[4] for d in D if d[2]==o]) for o in opps}
print(len(D),'games',len(opps),'opponents'); print({o:(round(wr[o],2),sum(d[2]==o for d in D)) for o in opps})
rng=np.random.default_rng(0)
def run(plies,smax=.75,which=None,quiet=False,shuffle=False):
    R=[]
    for d in D:
        if which and not which(wr[d[2]]): continue
        for r in d[5]:
            if r[0] in plies and abs(r[1])<smax: R.append((d,r)); break
    y=np.array([d[4] for d,_ in R]); op=np.array([opps.index(d[2]) for d,_ in R]); s=np.array([r[1] for _,r in R]); u=np.array([r[2] for _,r in R],float); o=np.array([r[3] for _,r in R],float); hm=np.array([r[5] for _,r in R],float); w=np.array([d[3] for d,_ in R],float); mob=np.array([r[4] for _,r in R],float)
    g=np.array([hash((d[0],d[1])) for d,_ in R]); ug,gi=np.unique(g,return_inverse=True)
    T=u+o; dm=u-o
    A=np.column_stack([np.eye(len(opps))[op],s,s*abs(s),s**3,w,s*np.array([wr[opps[i]] for i in op])])
    F=np.column_stack([T[:,0],T[:,1],T[:,2],T[:,3],T[:,4],T.sum(1),(T[:,4]==0),hm,mob,dm[:,1]-dm[:,2],dm[:,0],dm[:,3],s*T.sum(1),s*T[:,0],s*(T[:,4]==0),(u[:,2]==2)*1.-(o[:,2]==2)])
    F=(F-F.mean(0))/(F.std(0)+1e-9)
    if shuffle: F=F[rng.permutation(len(F))]
    B=np.column_stack([A,F]); fold=gi%10
    def cv(M,l,npen):
        p=np.zeros(len(y))
        for k in range(10):
            t=fold==k; Q=M[~t]; L=np.eye(M.shape[1])*l; L[:npen,:npen]=np.eye(npen)*1.
            p[t]=M[t]@np.linalg.solve(Q.T@Q+L,Q.T@y[~t])
        return p
    n=A.shape[1]; a=cv(A,1,n); b=cv(B,300.,n); ea,eb=(y-a)**2,(y-b)**2; d=ea-eb; gd=np.bincount(gi,d); se=np.sqrt(((gd-gd.mean())**2).sum())/len(y)
    sp=lambda x: np.sign(x)*np.sqrt(abs(x)); m=d.mean()
    Q=B; L=np.eye(B.shape[1])*300.; L[:n,:n]=np.eye(n); c=np.linalg.solve(Q.T@Q+L,Q.T@y)[n:]
    if not quiet: print(f'plies {plies} n {len(y)} mean {y.mean():.3f} draws {np.mean(y==.5):.2f}: explained spread {sp(m):.4f} [{sp(m-1.96*se):.4f}, {sp(m+1.96*se):.4f}] (share {100*m/ea.mean():.2f}%)', 'top:',sorted(zip(np.round(c,3),['P','N','B','R','Q','all','noQ','clock','mobility','N-B','dP','dR','s*all','s*P','s*noQ','bpair']),key=lambda z:-abs(z[0]))[:6])
for pl in ((29,30),(39,40),(49,50),(59,60)): run(pl)
print('shuffled'); run((39,40),shuffle=True)
print('against opponents we score most / least against'); q=np.median(list(wr.values()))
run((39,40),which=lambda w:w>q); run((39,40),which=lambda w:w<=q)
# plain table: result by pieces at |s|<0.25
for nm,f in(('stronger half',lambda w:w<=q),('weaker half',lambda w:w>q)):
    print(nm)
    for lo,hi in((0,18),(18,22),(22,26),(26,33)):
        v=[d[4] for d in D if f(wr[d[2]]) for r in d[5] if r[0] in(39,40) and abs(r[1])<.25 and lo<=sum(r[2])+sum(r[3])+2<hi]; print(f'  men {lo}-{hi-1}: {np.mean(v):.3f} +-{1.96*np.std(v)/len(v)**.5:.3f} n {len(v)}')
