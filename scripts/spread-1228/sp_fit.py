import sys,glob,math,numpy as np
rows=set()
for f in glob.glob(sys.argv[1]+'.*.dump'):
    for l in open(f):
        p=l.split()
        if len(p)!=20 or p[0]=='E' or abs(int(p[4]))>2500: continue
        rows.add((int(p[1]),p[19],int(p[4]),int(p[5]))+tuple(map(float,p[6:19])))
A=np.array([(r[0],r[2],r[3])+r[4:] for r in rows]);root=A[:,0];y=np.minimum(np.abs(A[:,1]-A[:,2]),600)+.5;Z=A[:,3:]
def fit(Z,y):
    w=np.zeros(Z.shape[1]);w[0]=math.log(y.mean())
    for _ in range(80):
        r=y*np.exp(-np.clip(Z@w,0,8));g=Z.T@(1-r)/len(y)+1e-4*w;H=(Z*r[:,None]).T@Z/len(y)+1e-3*np.eye(len(w));w-=np.clip(np.linalg.solve(H,g),-1,1)
    return w
rk=lambda x:np.argsort(np.argsort(x))
p=np.zeros(len(y));f=root%5
for k in range(5): p[f==k]=Z[f==k]@fit(Z[f!=k],y[f!=k])
gs=Z[:,10]>0
print('leaf states',len(y),'roots',len(set(root)),'mean|e| %.1f guess %.1f searched %.1f'%(y.mean(),y[gs].mean(),y[~gs].mean()),'guess bias %.1f'%np.median((A[:,2]-A[:,1])[gs]))
for n,m in (('all',gs|~gs),('searched',~gs)):
    q=np.argsort(p[m]);print(n,'held-out Spearman %.3f'%np.corrcoef(rk(p[m]),rk(y[m]))[0,1],'by fifth',[round(y[m][c].mean()) for c in np.array_split(q,5)])
w=fit(Z,y);print(w.round(2).tolist());w[0]+=math.log(1.25)
open(sys.argv[2],'w').write('%.2f\n%s\n'%(1.25*y.mean(),' '.join('%.5f'%x for x in w)))
