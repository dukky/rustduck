import json,sys,glob,numpy as np
rows=[json.loads(l) for f in sorted(glob.glob(sys.argv[1]+'/out*.jsonl')) for l in open(f)]
P=lambda x:1/(1+np.exp(-np.clip(x,-3000,3000)/300)); rng=np.random.default_rng(3)
arms=list(rows[0]['R']); g=np.array([r['line'] for r in rows])
L={a:np.array([0. if not r['J'] else 100*(P(max(v for v in r['J'].values() if v is not None))-P(r['J'][r['R'][a]] if r['J'][r['R'][a]] is not None else 0)) for r in rows]) for a in arms}
def boots(g):
    u,i=np.unique(g,return_inverse=True); n=len(u); return i,[np.bincount(rng.integers(0,n,n),minlength=n) for _ in range(2000)]
def ci(x,g):
    i,W=boots(g); s=np.bincount(i,x); c=np.bincount(i); b=[(w@s)/(w@c) for w in W]; return '%+.3f [%+.3f,%+.3f]'%(x.mean(),*np.percentile(b,[2.5,97.5]))
sec=np.mean([r['sec'] for r in rows]); print('positions',len(rows),'lines',len(set(g)),'sec/pos %.1f'%sec)
quiet=np.array([not r['caps'][0] for r in rows]); same=lambda a,b:np.mean([r['R'][a]==r['R'][b] for r in rows])
for n,m in(('dev',g<200),('HELD OUT',g>=200),('all',g>=0),('all, deep move quiet',quiet),('all, deep move capture',~quiet)):
    print('==',n,m.sum(),'base loss %.3f'%L['base'][m].mean() if m.sum() else '')
    if m.sum()<50: continue
    for a in arms[1:]:
        if n.startswith('all,') and a not in('A','B0','B2','n150','n400'): continue
        print(f'  {a:8s}',ci((L[a]-L['base'])[m],g[m]),'differs %.0f%%'%(100*np.mean([r['R'][a]!=r['R']['base'] for r,k in zip(rows,m) if k])),'= deep move %.1f%% (base %.1f)'%tuple(100*np.mean([r['R'][z]==r['deep'][0][1:] for r,k in zip(rows,m) if k]) for z in(a,'base')))
# information: which candidates are own later moves of the deep line
def w(r,k):
    o={}
    for i,l in enumerate(x for x in r['plans'][k] if x.startswith('fm ')):
        for m in l.split(']')[1].split(): o[m]=o.get(m,0)+1/(i+1)
    return o
X=[];Y=[];G=[];Q=[];prev={}
for r in rows:
    y=set(r['deep'][2::2]); tt=r['ttline'][0::2]; W=[w(r,k) for k in('0me','2me')]; O=prev.get(r['stage'],({},{})); prev[r['stage']]=W
    opp=w(r,'2op'); osq={}
    for m,v in opp.items(): osq[m[3:5]]=osq.get(m[3:5],0)+v
    sq={}
    for m,v in W[1].items(): sq[m[3:5]]=sq.get(m[3:5],0)+v
    F=[f.split() for f in r['feat']]; hs=np.array([float(f[3]) for f in F]); rk=np.argsort(np.argsort(-hs))/len(F)
    seen=set()
    for f,k in zip(F,rk):
        m=f[0]
        if m in seen: continue
        seen.add(m); v=np.clip(float(f[2]),-600,600)/100; leg=f[1]=='1'
        planted=(m in y)*(rng.random()<.3)+(rng.random()<.02)
        X.append([1,leg,float(f[3])/8192,k,m in tt[:1],m in tt[1:],v,leg*(v>0),int(m[0])==0,int(m[0])==5, W[0].get(m,0),m in W[0],W[1].get(m,0),m in W[1],sq.get(m[3:5],0), O[0].get(m,0),m in O[0],O[1].get(m,0),m in O[1], osq.get(m[3:5],0),opp.get(m,0),planted]); Y.append(m in y); G.append(r['line'])
        Q.append(r['caps'][0])
X=np.array(X,float);Y=np.array(Y,float);G=np.array(G);Q=np.array(Q)
def fit(c):
    Z=X[:,c].copy(); Z[:,1:]=(Z[:,1:]-Z[:,1:].mean(0))/(Z[:,1:].std(0)+1e-9); s=np.zeros(len(Y))
    for k in range(5):
        t=G%5!=k; b=np.zeros(len(c))
        for _ in range(12):
            p=1/(1+np.exp(-Z[t]@b)); b+=np.linalg.solve((Z[t].T*(p*(1-p)))@Z[t]+np.eye(len(c)),Z[t].T@(Y[t]-p)-b)
        s[~t]=Z[~t]@b
    return s
auc=lambda s:(np.argsort(np.argsort(s))[Y>0].mean()-(Y.sum()-1)/2)/(len(Y)-Y.sum())
ll=lambda s:Y*np.log1p(np.exp(-s))+(1-Y)*np.log1p(np.exp(s))
print('== information: candidates',len(Y),'hits',int(Y.sum()),'per 1000 nats gained per hit')
B=list(range(10)); s0=fit(B); l0=ll(s0); print('  known things AUC %.4f'%auc(s0)); nh=Y.sum()/len(Y)
for n,c in(('plan qs',[10,11]),('plan d2',[12,13]),('plan d2+squares',[12,13,14]),('all own plans',[10,11,12,13,14]),('other position',[15,16,17,18]),('opponent plan',[19,20]),('planted',[21])):
    s=fit(B+c); d=(l0-ll(s))/nh*1000
    print(f'  +{n:16s} AUC {auc(s):.4f} gain',ci(d,G),'| quiet',ci(d[~Q],G[~Q]),'| tactical',ci(d[Q],G[Q]))
for n,i in(('plan qs',11),('plan d2',13),('other pos',18),('own 100k line',5)):
    m=X[:,i]>0; print(f'  {n}: marks {m.sum()/len(rows):.1f} a position, right {100*Y[m].mean():.1f}%, finds {100*Y[m].sum()/Y.sum():.1f}% of later line moves')
