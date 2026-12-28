# Laplace scale of |value at depth d - deep value|: exp(level_d + a*full + b*|s|/300 + c*ln(1+delta))
import sys,math,glob,numpy as np
from scipy.optimize import minimize
tr,te=[],[]
for f in glob.glob('err.*.txt'):
    for l in open(f):
        p=l.split(); i=int(p[0]); full=float(p[1]); q=int(p[3]); v=list(map(int,p[4:]))
        if len(v)<12 or abs(v[-1])>1500 or abs(q)>2000: continue
        ref=v[-1]; seq=[q]+v[:-4]
        for d,s in enumerate(seq[:21]):
            dl=0 if d==0 else min(abs(s-seq[d-1]),200)
            (tr if i%2==0 else te).append((i,d,full,min(abs(s),900)/300,math.log(1+dl),min(abs(s-ref),600)))
def fit(rows,useD):
    a=np.array(rows); d=a[:,1].astype(int); y=a[:,5]
    X=np.zeros((len(a),24)); X[:,0]=a[:,2];X[:,1]=a[:,3];X[:,2]=a[:,4]*useD; X[np.arange(len(a)),3+d]=1
    def nll(w):
        e=np.clip(X@w,-3,8); r=(y+.5)*np.exp(-e)
        g=X.T@(1-r)/len(y); return (e+r).mean()+1e-4*(w@w), g+2e-4*w
    w0=np.r_[0,0,0,np.full(21,3.)]
    return minimize(nll,w0,jac=True,method='L-BFGS-B').x,X,y
def ev(w,rows,useD):
    a=np.array(rows); d=a[:,1].astype(int); y=a[:,5]; e=w[3+d]+w[0]*a[:,2]+w[1]*a[:,3]+w[2]*a[:,4]*useD
    r=np.argsort(np.argsort(e)); r2=np.argsort(np.argsort(y))
    out=[]
    for D in (0,4,8,12):
        m=d==D; 
        if m.sum()>50: out.append((D,round(float(y[m].mean()),1),round(float(np.corrcoef(np.argsort(np.argsort(e[m])),np.argsort(np.argsort(y[m])))[0,1]),3)))
    return round(float((e+(y+.5)*np.exp(-e)).mean()),4),out
for useD,name in((0,'coef1.txt'),(1,'coef2.txt')):
    w,_,_=fit(tr,useD); print(name,'heldout nll, (depth, mean |err|, spearman):',ev(w,te,useD)); print(np.round(w,2).tolist())
    open(name,'w').write(' '.join('%.5f'%x for x in w))
print('rows',len(tr),len(te))
