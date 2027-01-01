# long2.py : depth 2-3 alone, with the child's hash entry; threshold at which the gate alone keeps as many as gate + question
s=open('long.py').read(); exec(s[:s.index("B=(.01")])
B=(.01,.02,.03,.04,.06,.08,.1,.15)
def kept(s,R): o=np.argsort(-s); c=R[o].cumsum()/max(1,R.sum()); return ' '.join('%5.1f'%(100*c[int(b*len(s))-1]) for b in B)
print('\nshares are of the quiets pruned at these depths',B)
c0='depth F sem g1 esc att see'.split(); c1=c0+'known cb cd cs cut ttb tts idx best'.split(); X=lambda A,c:A[:,[I[n] for n in c]]
T=np.concatenate([D[100],D[300]+np.eye(1,len(N),0)*50000]); 
for nm,sel in (('depth 1',lambda A:g(A,'depth')==1),('depth 2-3',lambda A:(g(A,'depth')>1)&(g(A,'depth')<4))):
    for b in (25,100,300):
        A=D[b]; A=A[sel(A)]; te=g(A,'root')%2==0; n=len(np.unique(g(D[b],'root'))); cn=n*NODES[b]/RATE[b]
        print(f'{nm} {b}k: {len(A)/cn:.3f} moves a node'); z=np.where(g(A,'see')==1,gate(A),-1e6)
        print('   caaf166b            ',kept(z[te],right(A)[te])); e=(g(A,'cb')==2)&(g(A,'cs')>0); bad=(g(A,'cb')==1)&(g(A,'cs')<=0)
        print('   + entry good first, bad out',kept(np.where(e,1e5,np.where(bad,-1e6,z))[te],right(A)[te]))
        for q,c in (('trees now',c0),('trees + entry, node',c1)):
            U=D[100][sel(D[100])]; t=g(U,'root')%2==1; m=G(max_iter=200,learning_rate=.07,max_leaf_nodes=24,min_samples_leaf=100,l2_regularization=1).fit(X(U,c)[t],right(U)[t]); print(f'   {q:20s}',kept(m.predict_proba(X(A,c)[te])[:,1],right(A)[te]))
A=D[25]; z=np.where(ok(A),gate(A),-1e6); k=((z>10)&(g(A,'w')==1)).sum(); print('gate alone, as many kept at 25k: threshold',np.sort(-z)[k]*-1)
# one a node: how often the first kept is the gate's first
