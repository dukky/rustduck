import sys; sys.argv=['x','data']
from an import *
C=np.cov(boot(DA)[1].T)/20; r=np.random.default_rng(3); Lc=np.linalg.cholesky(C+1e-9*np.eye(len(C)))
for b,t in((3,0),(3,10),(5,5),(5,20)):
    o=[]
    for k in range(25):
        E=r.normal(0,SG2**.5,len(elo)); 
        import an; an.elo=E+r.normal(0,se); f=an.fit(.01/b*(E+r.normal(0,t,len(E)))+Lc@r.normal(size=len(E)),C,np.ones(len(E),bool)); o.append((f[0],f[2],f[1][0]<=b<=f[1][1],f[3][0]<=t<=f[3][1]))
    o=np.array(o,float); print('true b',b,'t',t,'median b %.2f t %.0f, coverage %.2f %.2f'%(np.median(o[:,0]),np.median(o[:,1]),o[:,2].mean(),o[:,3].mean()))
