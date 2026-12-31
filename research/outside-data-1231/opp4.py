import pickle,re,numpy as np,collections
src=open('opp.py').read().split('out=[]')[0].replace('import chess,chess.pgn,re,sys,pickle,glob,os','import glob,re'); exec(src)
D=pickle.load(open('opp.pkl','rb')); O=[]
for f in F:
    t=open(f,errors='replace').read()
    for g in re.split(r'\n(?=\[Event )',t):
        if not re.search(r'\[Result "(1-0|0-1|1/2-1/2)"\]',g): continue
        body=' '.join(g.split('\n\n',1)[1].split()); O.append(' '.join(re.findall(r'([A-Za-z][\w=+#-]*|O-O(?:-O)?\+?) \{book\}',body)))
print(len(O),len(D),len(set(O)),'openings'); assert len(O)==len(D)
opps=sorted({d[2] for d in D}); wr={o:np.mean([d[4] for d in D if d[2]==o]) for o in opps}; q=np.median(list(wr.values()))
def rows(f,smax):
    R=[]
    for d,o in zip(D,O):
        if not f(wr[d[2]]): continue
        r=[r for r in d[5] if r[0] in(39,40) and abs(r[1])<smax]
        if r: R.append((d[4],sum(r[0][2])+sum(r[0][3])+2,r[0][1],d[3]*1.,d[2],o,o+d[2]))
    return R
def fe(R,key):    # fixed effects of key, and of opponent and colour
    k=np.unique([r[key] for r in R],return_inverse=True)[1]; w=np.array([wr[r[4]] for r in R]); X=np.array([[r[1],r[2],r[3]] for r in R],float); X=np.column_stack([X,w]); y=np.array([r[0] for r in R]); n=np.bincount(k)
    keep=n[k]>1; dm=lambda v:(v-(np.bincount(k,v)/n)[k])[keep]
    X=np.column_stack([dm(X[:,j]) for j in range(4 if key==5 else 3)]); y=dm(y); c,*_=np.linalg.lstsq(X,y,rcond=None); r=y-X@c; I=np.linalg.inv(X.T@X); kk=k[keep]; S=np.zeros((len(n),X.shape[1])); 
    for j in range(X.shape[1]): S[:,j]=np.bincount(kk,X[:,j]*r,len(n))
    V=I@S.T@S@I; return c[0],1.96*V[0,0]**.5,keep.sum(),X[:,0].std()
for nm,f in(('weaker opponents',lambda w:w>q),('stronger',lambda w:w<=q)):
    for smax in(.25,.5,1.,99):
        R=rows(f,smax); y=np.array([r[0] for r in R]); X=np.column_stack([[r[1] for r in R],[r[2] for r in R],[r[3] for r in R],[wr[r[4]] for r in R],np.ones(len(R))]).astype(float); c=np.linalg.lstsq(X,y,rcond=None)[0]
        a=fe(R,5); b=fe(R,6); print(f'{nm:17s} |s|<{smax}: points a man, plain {c[0]:.4f}; same opening {a[0]:.4f} +-{a[1]:.4f} (n {a[2]}, sd of men {a[3]:.1f}); same opening and opponent {b[0]:.4f} +-{b[1]:.4f} (n {b[2]}, sd {b[3]:.1f})')
