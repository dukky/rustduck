import sys,math,numpy as np
from collections import defaultdict
rng=np.random.default_rng(1)
R=[]
for f in sys.argv[1:]:
    for l in open(f):
        a,c=l.split(' C '); a=list(map(int,a.split())); c=list(map(int,c.split()))
        a[13]=a[12]
        if abs(a[13])>1200 or abs(a[10])>1500: continue
        cur=[(c[i],c[i+1]) for i in range(0,len(c),2)]
        at=lambda n:([s for q,s in cur if q<=n] or [cur[0][1]])
        k1=at(1000);k10=at(10000)
        R.append(dict(root=a[0],id=a[1],par=a[2],ply=a[3],kind=a[4],chk=a[5],cap=a[6],ph=a[7],hm=a[8],n=a[9],st=a[10],d50=a[11],d100=a[12],deep=a[13],k1=k1[-1],k1d=abs(k1[-1]-k1[-2]) if len(k1)>1 else 0,k10=k10[-1],k10d=abs(k10[-1]-k10[-2]) if len(k10)>1 else 0,k1r=np.std(k1[-4:]),k10r=np.std(k10[-4:])))
roots=sorted({r['root'] for r in R}); print('positions',len(R),'roots',len(roots))
col=lambda k:np.array([r[k] for r in R],float)
root=col('root');deep=col('deep');sg=np.where(col('ply')%2==0,1,-1)
def boot(f,B=300):
    ix=defaultdict(list)
    for i,x in enumerate(root): ix[x].append(i)
    v=[f(np.concatenate([ix[x] for x in rng.choice(roots,len(roots))])) for _ in range(B)]
    return '%.3f [%.3f, %.3f]'%(f(np.arange(len(R))),*np.percentile(v,[2.5,97.5]))
rk=lambda x:np.argsort(np.argsort(x+1e-6*rng.random(len(x))))
sp=lambda x,y:np.corrcoef(rk(x),rk(y))[0,1]
for nm in ('st','k1','k10','d50'):
    e=col(nm)-deep; a=np.abs(e)
    print('%-4s mean %+.1f sd %.0f mean|e| %.1f quantiles|e| 25/50/75/90/99: %s  kurtosis %.1f'%(nm,e.mean(),e.std(),a.mean(),np.percentile(a,[25,50,75,90,99]).round(),((e-e.mean())**4).mean()/e.var()**2))
# size forecast: Laplace scale, five folds by root
lg=lambda x:np.log1p(np.abs(x))
def X(nm):
    v=col(nm);b=[np.ones(len(R)),np.minimum(np.abs(v),900)/300,(np.minimum(np.abs(v),900)/300)**2,col('ph')/24,(col('ph')/24)**2,col('chk'),col('cap'),np.log(col('n')),col('hm')/50]
    if nm!='st': b+=[lg(col(nm)-col('st'))]
    if nm=='k1': b+=[lg(col('k1d')),lg(col('k1r'))]
    if nm=='k10': b+=[lg(col('k10d')),lg(col('k10r')),lg(col('k10')-col('k1'))]
    return np.stack(b,1)
def fit(Z,y):
    w=np.zeros(Z.shape[1]);w[0]=math.log(y.mean()+1)
    for _ in range(60):
        r=y*np.exp(-np.clip(Z@w,0,8)); g=Z.T@(1-r)/len(y)+2e-4*w; H=(Z*r[:,None]).T@Z/len(y)+2e-3*np.eye(len(w)); w-=np.clip(np.linalg.solve(H,g),-1,1)
    return w
fold=np.array([hash((int(x),3))%5 for x in root]); FS={}
for nm in ('st','k1','k10'):
    y=np.abs(col(nm)-deep)+.5; y=np.minimum(y,600); Z=X(nm); p=np.zeros(len(y)); p0=np.zeros(len(y)); pv=np.zeros(len(y))
    for k in range(5):
        tr=fold!=k; p[~tr]=Z[~tr]@fit(Z[tr],y[tr]); p0[~tr]=math.log(y[tr].mean()); Zv=Z[:,:5]; pv[~tr]=Zv[~tr]@fit(Zv[tr],y[tr])
    p=np.clip(p,0,8); FS[nm]=p; q=np.argsort(p); d=[q[i::1][:0] for i in range(0)]
    ll=lambda i:np.mean((p0+y*np.exp(-p0)-p-y*np.exp(-p))[i])
    print(nm,'size forecast, held out: Spearman',boot(lambda i:sp(p[i],y[i])),'| value+material only %.3f'%sp(pv,y),'| log-lik gain',boot(ll),'| mean |e| by fifth of forecast',[round(y[c].mean()) for c in np.array_split(q,5)])
    print('   weights',fit(Z,y).round(2).tolist())

print('stm view: up = deep value higher than the estimate')
for nm in ('st','k1','k10'):
    e=deep-col(nm); up=np.minimum(np.maximum(e,0),600)+.5; dn=np.minimum(np.maximum(-e,0),600)+.5; Z=X(nm); P=[]
    for y in (up,dn):
        p=np.zeros(len(y))
        for k in range(5): p[fold==k]=Z[fold==k]@fit(Z[fold!=k],y[fold!=k])
        P.append(p)
    d=np.exp(P[0])-np.exp(P[1]); q=np.array_split(np.argsort(P[0]-P[1]),5)
    print(nm,'share up %.2f mean up %.0f down %.0f | Spearman up %s down %s | cross up-forecast on down %.2f | signed error explained (R2) %s | mean signed error by fifth of up/down ratio'%((e>0).mean(),up.mean(),dn.mean(),boot(lambda i:sp(P[0][i],up[i])),boot(lambda i:sp(P[1][i],dn[i])),sp(P[0],dn),boot(lambda i:1-((e[i].clip(-600,600)-d[i])**2).sum()/((e[i].clip(-600,600)-e[i].clip(-600,600).mean())**2).sum())),[round(e[c].mean()) for c in q])
# the best of n noisy siblings: how much its value is flattered
