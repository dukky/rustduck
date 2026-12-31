import pickle,numpy as np,collections
D=pickle.load(open('opp.pkl','rb')); opps=sorted({d[2] for d in D}); wr={o:np.mean([d[4] for d in D if d[2]==o]) for o in opps}; q=np.median(list(wr.values()))
K=collections.defaultdict(list)
for d in D: K[(d[0],d[2],d[1])].append(d)
print(collections.Counter(len(v) for v in K.values()))
for nm,f in(('weaker opponents',lambda w:w>q),('stronger',lambda w:w<=q)):
  for smax in(.5,99):
    a=[];b=[]
    for k,v in K.items():
        if len(v)!=2 or not f(wr[k[1]]): continue
        z=[]
        for d in v:
            r=[r for r in d[5] if r[0] in(39,40) and abs(r[1])<smax]
            if r: z.append((d[4],sum(r[0][2])+sum(r[0][3])+2,r[0][1],d[3]))
        if len(z)==2: a.append((z[0][0]-z[1][0],z[0][1]-z[1][1],z[0][2]-z[1][2],z[0][3]*1.-z[1][3])); b.append((np.mean([z[0][0],z[1][0]]),np.mean([z[0][1],z[1][1]]),np.mean([z[0][2],z[1][2]]),wr[k[1]]))
    a=np.array(a);b=np.array(b)
    def ols(y,X):
        X=np.column_stack(X); c=np.linalg.solve(X.T@X,X.T@y); r=y-X@c; V=np.linalg.inv(X.T@X)@((X*r[:,None]).T@(X*r[:,None]))@np.linalg.inv(X.T@X); return c[0],1.96*V[0,0]**.5
    print(nm,'|score|<',smax,len(a),'pairs; points a man: within pairs %.4f +-%.4f;'%ols(a[:,0],(a[:,1],a[:,2],a[:,3])),'between pairs %.4f +-%.4f'%ols(b[:,0],(b[:,1],b[:,2],b[:,3],np.ones(len(b)))),'| sd of the difference in men %.1f, between openings %.1f'%(a[:,1].std(),b[:,1].std()))
