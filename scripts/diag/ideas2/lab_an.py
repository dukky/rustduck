import numpy as np,sys,re
K=float(sys.argv[1]); sg=lambda x:1/(1+np.exp(-np.clip(x,-3000,3000)/K))
def load(f,g=()):
    S=[];F=[]
    for l in open(f):
        a,b=l.split(' | '); S.append([float(x) for x in a.split()[1:]]); F.append(b.strip())
    return np.array(S),F
def feats(F):
    X=np.zeros((len(F),768),'f4'); n=np.zeros(len(F))
    for i,f in enumerate(F):
        p,s=f.split()[:2]; r=7;c=0
        for ch in p:
            if ch=='/': r-=1;c=0
            elif ch.isdigit(): c+=int(ch)
            else:
                k='pnbrqk'.index(ch.lower()); w=ch.isupper(); own=w==(s=='w'); sq=(r if s=='w' else 7-r)*8+c
                X[i,(0 if own else 384)+k*64+sq]=1; c+=1; n[i]+=1
    return X,n
def cat(ps):
    A=[load(p) for p in ps]; return np.concatenate([a for a,_ in A]),sum([f for _,f in A],[])
rng=np.random.default_rng(1)
S,F=cat(['own.r00.lab','own.r02.lab','own.q00.lab','own.q02.lab']); X,n=feats(F)
ok=(np.abs(S)<2000).all(1); S,X,n=S[ok],X[ok],n[ok]
st,a,b=sg(S[:,0]),sg(S[:,1]),sg(S[:,2]); y=b-a
print('own',len(y),'rms static-5k %.4f static-20k %.4f 20k-5k %.4f mean %.5f'%(np.sqrt(((st-a)**2).mean()),np.sqrt(((st-b)**2).mean()),np.sqrt((y**2).mean()),y.mean()))
def oof(Z,y,lams=(1,10,100,1000,10000)):
    fold=rng.integers(0,5,len(y)); best=None
    for lam in lams:
        p=np.zeros(len(y))
        for k in range(5):
            t=fold!=k; m=Z[t].mean(0); A=Z[t]-m; w=np.linalg.solve(A.T@A+lam*np.eye(Z.shape[1]),A.T@(y[t]-y[t].mean())); p[~t]=(Z[~t]-m)@w+y[t].mean()
        g=y*0+y**2-(y-p)**2; v=(g.mean(),1.96*g.std()/len(y)**.5,lam)
        if best is None or v[0]>best[0]: best=v
    return best
c=S[:,0]/400; H=np.stack([c,np.abs(c),c**2,c**3,n/32,n/32*c,st,(n/32)**2],1)
H2=np.concatenate([H]+[(np.clip((S[:,0]-e)/50,0,1)*f)[:,None] for e in range(-600,600,50) for f in (n<12,(n>=12)&(n<22),n>=22)],1)
for nm,Z in (('static+phase',H2),('pieces',X),('pieces+static',np.concatenate([X,X[:,:]*st[:,None],H2],1))):
    for tn,t in (('20k-5k',y),('control: shuffled',rng.permutation(y))):
        g=oof(Z.astype('f8'),t); print(nm,tn,'predictable variance %.6f +- %.6f -> loss ceiling %.6f (lam %g)'%(g[0],g[1],.25*g[0],g[2]))
D,_=load('deep.p00.lab'); D=D[(np.abs(D)<2000).all(1)]; q=[sg(D[:,i]) for i in range(4)]
print('deep',len(D),'rms vs 100k: static %.4f 5k %.4f 20k %.4f'%tuple(np.sqrt(((q[i]-q[3])**2).mean()) for i in range(3)))
# L2
G={'own':(S[:,:2],n)}
for nm,ps in (('t80',['t80.p00.lab']),('search',['srch.p00.lab'])):
    s,f=cat(ps); _,m=feats(f); o=(np.abs(s)<2000).all(1); G[nm]=(s[o],m[o])
def e2(s): return (sg(s[:,0])-sg(s[:,1]))**2
def cell(s,m): return np.minimum(m//6,5)*8+np.minimum(np.abs(s[:,1])//100,7)
C={k:(e2(s),cell(s,m)) for k,(s,m) in G.items()}
for k,(e,c) in C.items(): print(k,len(e),'mse %.5f +- %.5f'%(e.mean(),1.96*e.std()/len(e)**.5),'mean men %.1f mean|cp| %.0f'%(G[k][1].mean(),np.abs(G[k][0][:,1]).mean()))
es,cs=C['search']; h=np.bincount(cs.astype(int),minlength=48)/len(cs)
for k in ('own','t80'):
    e,c=C[k]; c=c.astype(int); w=np.bincount(c,minlength=48)/len(c); ok=(w>0)&(h>0); r=np.where(ok,h/np.maximum(w,1e-12),0)[c]
    print('matched',k,'mse %.5f'%((e*r).sum()/r.sum()),'ratio search/%s %.2f'%(k,es.mean()/((e*r).sum()/r.sum())))
