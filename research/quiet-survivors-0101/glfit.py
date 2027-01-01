# cheap gates for pruned quiets: share of right survivors kept at a given number of questions. Split by position, fitted on half.
import numpy as np
from sklearn.ensemble import HistGradientBoostingClassifier as G
from sklearn.linear_model import LogisticRegression as LR
A=[]
for w,f in enumerate(('gl.0','gl.4','gl.2','gl.6')):
    for l in open(f):
        t=l.split()
        if len(t)!=18: continue
        A.append([w*10**5+int(t[0]),hash(t[1])%2**31,int(t[2]),t[3]=='F']+[int(x) for x in t[4:]])
A=np.array(A,float); root,node,d,F,idx,hist,sem,g1,g2,g3,g4,esc,bad,att,see,top,w,r=A.T
print(len(A),'moves',int(w.sum()),'survivors',int(r.sum()),'right; by depth',[(k,int(r[d==k].sum()),int((d==k).sum())) for k in range(1,9)],'L',int(r[F==0].sum()),'F',int(r[F==1].sum()))
gain=top-sem; ok=abs(gain)<600
for n,g in (('g1 piece-to, top',g1),('g2 piece-to, mean',g2),('g3 threat-from-to, mean',g3),('g4 prev x piece-to, mean',g4)): print(n,'explains of the change of value: %.3f'%(np.corrcoef(g[ok],gain[ok])[0,1]**2))
te=root%2==0; B=(.01,.02,.03,.05,.07,.1,.15)
def show(n,s,m=te):
    o=np.argsort(-s[m]); R=r[m][o].cumsum()/r[m].sum(); print(f'{n:44s}',' '.join('%5.1f'%(100*R[int(b*m.sum())-1]) for b in B))
print('right ones kept (%) at asked share', B)
show('static alone',sem); show('static + g1 (now)',sem+g1); show('now, losing exchange out',np.where(see==1,sem+g1,-9999)); show('now, lesser attacker out',np.where(bad==0,sem+g1,-9999))
X=np.stack([np.ones(len(A)),sem,g1,g2,g3,g4,hist/16384,esc,bad,att>0,att>1,att>2,see,d==1,np.minimum(idx,20)],1)
tr=~te&ok
def lin(cols):
    c=np.linalg.lstsq(X[tr][:,cols],gain[tr],rcond=None)[0]; return X[:,cols]@c,c
for n,cols in (('value forecast: g2',[0,3]),('g1 g2',[0,2,3]),('g1-g4',[0,2,3,4,5]),('g1 g2 + board facts',[0,2,3,7,8,9,10,11,12]),('all linear',[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14])):
    p,c=lin(cols); show(n+', static + forecast',sem+p); print('      ',np.round(c,2), 'explains %.3f'%(1-((gain-p)[te&ok]**2).sum()/((gain-gain[te&ok].mean())[te&ok]**2).sum()))
def cls(n,cols,clip=True):
    Z=X[:,cols].copy(); Z=np.column_stack([Z,np.clip(sem,-300,100)**2/1e4,np.clip(sem+g1,-200,100)]) 
    Z=np.clip(Z,-400,400); mu,sd=Z[~te].mean(0),Z[~te].std(0)+1e-9; m=LR(C=1,max_iter=300).fit(((Z-mu)/sd)[~te],r[~te]); show(n,m.decision_function((Z-mu)/sd))
cls('logistic: static g1 depth',[1,2,13]); cls('logistic + board facts',[1,2,7,8,9,10,11,12,13]); cls('logistic all',[1,2,3,4,5,6,7,8,9,10,11,12,13,14])
def gb(n,cols): m=G(max_iter=150,learning_rate=.08,max_leaf_nodes=15,min_samples_leaf=200).fit(X[~te][:,cols],r[~te]); show('trees: '+n,m.predict_proba(X[:,cols])[:,1])
gb('static g1',[1,2]); gb('static g1 depth facts',[1,2,7,8,9,10,11,12,13]); gb('all',list(range(1,15)))
