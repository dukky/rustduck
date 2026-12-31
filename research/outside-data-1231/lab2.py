from lab import *
import collections
sc,res,pc,C,ocb,f=load('~/rustduck-data/val-g19.bin')
nb=np.r_[True,(pc[1:]>pc[:-1])|(res[1:]!=res[:-1])]; game=np.cumsum(nb)-1; blk=game//5
a,b=feats(sc,pc,C,ocb); y=res; pa,pb=cv(a,y,blk),cv(b,y,blk); d=(pa-y)**2-(pb-y)**2; tot=((pa-y)**2).sum()
m=pc<=10; print('share of gain from <=10 pieces',d[m].sum()/d.sum(), 'positions a game <=10:',m.sum()/len(np.unique(game[m])))
fl=np.where(sc<0,1,0); S=sg(np.abs(sc)/400); R=np.where(sc<0,1-y,y)
sig=collections.defaultdict(list); W=np.where(fl[:,None]==1,C[:,[5,6,7,8,9,0,1,2,3,4]],C)
key=(W*(12**np.arange(10))).sum(1); 
u,inv=np.unique(key[m],return_inverse=True); D=np.bincount(inv,d[m]); n=np.bincount(inv); ms=np.bincount(inv,S[m])/n; mr=np.bincount(inv,R[m])/n; G=np.array([0]*len(u))
gg=game[m]; 
for i in np.argsort(-D)[:25]:
    k=u[i]; c=[k//12**j%12 for j in range(10)]; nm=''.join('PNBRQ'[j]*c[j] for j in (4,3,2,1,0))+' v '+''.join('PNBRQ'[j]*c[5+j] for j in (4,3,2,1,0))
    print(f'{nm:16s} n {n[i]:6d} games {len(np.unique(gg[inv==i])):4d} score {ms[i]:.3f} result {mr[i]:.3f} share of all {D[i]/d.sum():.3f}')
print('score bins at <=10 pieces: score, result, n, games; then 25+ pieces')
for mm in (m,(pc>24)):
    for lo,hi in ((0,50),(50,100),(100,200),(200,300),(300,500),(500,800),(800,3000)):
        t=mm&(np.abs(sc)>=lo)&(np.abs(sc)<hi); print(lo,hi,round(S[t].mean(),3),round(R[t].mean(),3),t.sum(),len(np.unique(game[t])))
