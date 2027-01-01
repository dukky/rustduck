# know.py : how well can each group of facts tell confirmed good from the rest when false confirmations count too? trees as the bound
from forms import *; from head_marks import marks
D,W=view('h0'); te=D['game']%5==0; tr=~te; G_=(D['first']>0)&(D['truth']>0); B_=(D['first']>0)&(D['n_high']==0); E={k:v[te] for k,v in D.items()}; w=W[np.minimum(D['n_depth'],14).astype(int)]
z,wo=marks(D); print('tables, old label'); report2(E,(z+wo)[te],W); print('G',G_[te].mean(),'B',B_[te].mean())
def two(nm,cols,rho):
    f=lambda y:G(max_leaf_nodes=63,max_iter=150,learning_rate=.08,l2_regularization=5,min_samples_leaf=200,random_state=1).fit(X(D,cols)[tr],y[tr]).predict_proba(X(D,cols)[te])[:,1]
    a,b=f(G_),f(B_); print(nm,'auc confirmed',round(auc(G_[te],a),4),'false',round(auc(B_[te],b),4),'good against false',round(auc(G_[te][(G_|B_)[te]],(a/(a+b))[(G_|B_)[te]]),4))
    cost=np.exp(-wo[te])*w[te]
    for r in rho: v=w[te]*(a-r*b)/cost; print('   false counted',r,end=' '); report2(E,v,W)
for nm,c in dict(A=A,F=F,C=C,V=V,Q=V+['v1','cq']).items():
    if nm!='Q' or 'cq' in D: two(nm,c,(0,.5,1))
