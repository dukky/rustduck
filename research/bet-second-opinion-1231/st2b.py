"""st2b.py: the decisions with an effect alone, as their part of the mean over all decisions of the two passes (other decisions counted as zero)"""
import sys; sys.argv=["stage2.py","report"]
exec(open("stage2.py").read().split("g = lambda t")[0])
T=len(D); nc=np.bincount(cls,minlength=4); s0=flag==1
def part(z,wt): 
    y=z[s0]*wt[s0]; m=y.sum()/1; se=(y*y).sum()**.5; return "%+.5f [%+.5f, %+.5f]"%(m,m-1.96*se,m+1.96*se)
one=np.ones(n)/T
print("per decision: reproducible variance cut",part(rep[:,0],one),"full",part(rep[:,1],one),"; prize",part(cross,one),"; mean effect cut",part(e[:,:,0].mean(1),one),"full",part(e[:,:,1].mean(1),one), "; seed-luck best arm", part((v.max(2)-v[:,:,0]).mean(1),one))
NN=np.array([N[(c==q)].mean() for q in range(4)]); w=N/nc[c]
print("summed over the decisions of a search: prize",part(cross,w))
print("inside the group:", s0.sum(), "mean |effect| cut/full", np.abs(e[s0].mean(1)).mean(0).round(3), "rep var", rep[s0].mean(0).round(3), "of", var[s0].mean(0).round(3), "prize", cross[s0].mean().round(4))
# all ten seeds against a two-sided sign: how many decisions have a mean effect of 1 point or more that five seeds and the other five share
a,b=e[:,:5].mean(1),e[:,5:].mean(1); print("same sign and both at least 0.5 point:", [(int(((a[s0,j]>.5)&(b[s0,j]>.5)).sum()), int(((a[s0,j]<-.5)&(b[s0,j]<-.5)).sum()), "opposite", int(((a[s0,j]>.5)&(b[s0,j]<-.5)|(a[s0,j]<-.5)&(b[s0,j]>.5)).sum())) for j in (0,1)])
# who are they: class, ply, index, reduction, margin
Fv={(w[0],w[1],w[3]):list(map(float,w[4].split())) for w in D}; A=np.array([Fv[(w[0],w[1],w[3])] for w in D]); y=np.array([fl(w) for w in D]); G=np.array([an.grp(w[0]) for w in D])
for nm,k in (("depth",0),("ply",1),("index",2),("reduction",3),("cut node",4)):
    print(nm, [(int(q), int((A[:,k]==q).sum()), round(100*y[A[:,k]==q].mean(),1)) for q in np.unique(A[:,k])[:9]])
from sklearn.ensemble import HistGradientBoostingClassifier as H; from sklearn.metrics import roc_auc_score as auc
u=np.unique(G,return_inverse=True)[1]; fo=np.random.default_rng(0).permutation(u.max()+1)[u]%5; p=np.zeros(T)
for q in range(5): p[fo==q]=H(max_depth=3,max_iter=80,learning_rate=.05).fit(A[fo!=q],y[fo!=q]).predict_proba(A[fo==q])[:,1]
o=np.argsort(-p); print("which decisions matter, foretold out of fold from depth, ply, index, reduction, node kind, margin, history, time: AUC",round(auc(y,p),3),"; top tenth holds",round(y[o[:T//10]].sum()/y.sum(),3))
