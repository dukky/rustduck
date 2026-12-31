# Can the present net's own hidden numbers produce the step to the mean of three nets? And rare rows, idle columns.
from ev import *
import time
F=[l.strip() for l in open('big.fen')]; T=np.array(range(len(F)))
n=N(DD/'h1024.net','../out-training/net/nnue.bin,../out-training/net/rel.bin'); d=n.d; h=d.columns//2
X=np.empty((len(F),2*h),np.float32); Z=np.empty((len(F),16+32),np.float32); act=np.zeros(d.columns); B=np.empty(len(F),int)
rp=np.zeros(len(n.P),np.int64); rr=np.zeros(75040,np.int64); rows=[]
for i,f in enumerate(F):
    board,stm=netref.parse_fen(f); A=[]; R=[]
    for side in (stm,1-stm):
        p,r=n.n.inputs(board,side); a=(n.P[p].sum(0,dtype=np.int32)<<n.n.shift)+n.bias
        if r: a[n.rc]+=n.R[r].sum(0,dtype=np.int32)
        a=np.clip(a,0,255); act+=a>0; A.append(a.astype(np.int64)); rp[p]+=1; rr[r]+=1; R.append((p,r))
    rows.append(R); b=B[i]=min(max(len(board)-2,0)*8//32,7)
    x=np.concatenate([(a[:h]*a[h:]+256)>>9 for a in A]); X[i]=x; W,b1,w2,b2,w3,b3=n.L[b]
    z=(x.astype(float)@W)/(255*255/512*64)+b1; u=np.clip(z[:-1],0,1)**2; t=np.clip(w2[:,:15]@u+b2,0,1)**2; Z[i,:16]=z; Z[i,16:]=t
print('columns never on',(act==0).sum(),'under 0.1%',(act<.002*len(F)).sum(),'under 1%',(act<.02*len(F)).sum(),'mean on',act.mean()/len(F)/2)
print('piece rows seen',(rp>0).mean(),'relation rows seen',(rr>0).mean(),'share of activations from the rarest half of relation rows',np.sort(rr)[:37520].sum()/rr.sum())
sg=lambda v:1/(1+np.exp(-v)); V={k:np.load(f'big/{k}.npy') for k in ('new','old','rel512c','h1024-rel512c')}
K={'new':288,'old':292,'rel512c':288,'h1024-rel512c':288}; S={k:sg(V[k]/K[k]) for k in V}
half=np.random.default_rng(3).permutation(len(F)); tr,te=half[:110000],half[110000:]
def ridge(M,y,l):
    mu=M[tr].mean(0); G=(M[tr]-mu).astype(np.float64); w=np.linalg.solve(G.T@G+l*np.eye(G.shape[1]),G.T@(y[tr]-y[tr].mean())); p=(M[te]-mu)@w+y[tr].mean(); r=y[te]; return 1-((r-p)**2).sum()/((r-r.mean())**2).sum()
one=np.eye(8,dtype=np.float32)[B]; Zb=(Z[:,:,None]*one[:,None,:]).reshape(len(F),-1)
Fx=X[:, (X>0).mean(0)>1e-4]
for nm,ts in (('mean of three (new, rel512c, h1024-rel512c)',('new','rel512c','h1024-rel512c')),('new and old at .35',None)):
    m=np.mean([S[k] for k in ts],0) if ts else .65*S['new']+.35*S['old']; y=m-S['new']
    print(nm,'step rms',np.sqrt((y**2).mean()))
    print('  R2 from score and bucket',ridge(np.c_[S['new'],S['new']**2,S['new']**3,one],y,1e-3),' small layers by bucket',ridge(np.c_[S['new'],S['new']**2,Zb],y,1.))
    s=X.max(); print('  1024 products',[round(ridge(np.c_[S['new'],Fx/100.],y,l),4) for l in (10,100,1000)])
    P=np.zeros((len(F),768),np.float32)
    for i,R in enumerate(rows): P[i,np.array(R[0][0])%768]=1
    print('  plain piece placement',ridge(P,y,100.),'products and placement',ridge(np.c_[S['new'],Fx/100.,P],y,100.))
np.savez('rare.npz',rp=rp,rr=rr)
# errors on the judged positions by rarity of their rows
t=np.loadtxt('q.truth'); Q=[l.strip() for l in open('q.fen')]; r1=[];r2=[]
for f in Q:
    board,stm=netref.parse_fen(f); a=[n.n.inputs(board,s) for s in (0,1)]
    r1.append(min(rp[p].min() for p,_ in a)); r2.append(np.mean([ (rr[r]<20).mean() if r else 0 for _,r in a]))
E={k:sg(np.load(f'all/{k}.npy')/K[k])-t for k in K}
for nm,r in (('rarest piece row',np.array(r1)),('share of rare relation rows',np.array(r2))):
    q=np.argsort(np.argsort(r+1e-9*np.arange(len(r))))*4//len(r); print(nm)
    for g in range(4):
        m=q==g; print('  quarter',g,f'median {np.median(r[m]):.3f}',*[f'{k} {1e3*(E[k][m]**2).mean():.2f}' for k in E],f"full v tenth {100*((E['new'][m]**2).mean()/(E['h1024-rel512c'][m]**2).mean()-1):+.1f}%  mix3 v new {100*(((E['new']+E['rel512c']+E['h1024-rel512c'])[m]/3)**2).mean()/(E['new'][m]**2).mean()-100:+.1f}%")
