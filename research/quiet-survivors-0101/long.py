# long.py : what fades from 25,000 to 300,000 nodes? logs b25.* b100.* b300.* of gatelog2.patch; split by position
import numpy as np, glob, sys, warnings; warnings.filterwarnings('ignore')
from sklearn.ensemble import HistGradientBoostingClassifier as G
N='root key depth F idx hist sem g1 mean ft cont esc bad att see cut imp ttd ttb tts pv null ttm rootd ply best checks known cb cd cs top w r'.split(); I={n:i for i,n in enumerate(N)}
def load(b):
    A=[]
    for j,f in enumerate(sorted(glob.glob(f'b{b}.*'))):
        a=np.loadtxt(f,dtype=np.float32,converters={1:lambda s:float(int(s)%16777213),3:lambda s:float(s in('F',b'F'))},encoding=None); a[:,0]+=j*10000; A.append(a)
    return np.concatenate(A)
D={b:load(b) for b in (25,100,300)}; NODES={25:25e3,100:1e5,300:3e5}; RATE={25:16,100:64,300:192}
g=lambda A,n:A[:,I[n]]
def right(A): return (g(A,'w')==1)&(((g(A,'depth')==1)&(g(A,'r')>=2))|((g(A,'depth')>1)&(g(A,'r')%2==1)))
def gate(A): return g(A,'sem')+np.clip(g(A,'g1'),-150,300)/2+72*g(A,'esc')+56*(g(A,'att')>0)
ok=lambda A:(g(A,'depth')<=3)&(g(A,'see')==1)
for b,A in D.items():
    n=len(np.unique(g(A,'root'))); cn=n*NODES[b]/RATE[b]; R=right(A); W=g(A,'w')==1; d=g(A,'depth')
    print(f'\n== {b}k nodes: {n} searches, {len(A)} pruned quiets, {len(A)/cn:.2f} a node; survivors {1000*W.sum()/cn:.2f}, right {1000*R.sum()/cn:.2f} a thousand nodes; right also 2 deeper {100*(g(A,"r")[W]>=2).mean():.0f}% of survivors')
    print('   by depth: '+' '.join(f'{k}: moves {100*(d==k).mean():.0f}% right {1000*R[d==k].sum()/cn:.3f}/1000 ({100*R[W&(d==k)].mean() if (W&(d==k)).any() else 0:.0f}% of survivors);' for k in range(1,8)))
    p=ok(A)&(gate(A)>10); print(f'   gate of caaf166b: asks {100*p.mean():.2f}% = {1000*p.sum()/cn:.1f}/1000, finds {100*R[p].sum()/R.sum():.1f}% of the right, {1000*R[p].sum()/cn:.3f}/1000; by depth '+' '.join(f'{k}: {100*R[p&(d==k)].sum()/max(1,R[d==k].sum()):.0f}%' for k in (1,2,3)))
    print('   gain table: mean %.0f, over 100: %.1f%%, over 300: %.1f%%; explains %.3f of the change of value; static value explains %.3f of value'%(g(A,'g1').mean(),100*(g(A,'g1')>100).mean(),100*(g(A,'g1')>300).mean(),np.corrcoef(g(A,'g1'),np.clip(g(A,'top')-g(A,'sem'),-600,600))[0,1]**2,np.corrcoef(g(A,'sem'),g(A,'top'))[0,1]**2))
    for nm,s in (('a reply check after the move',g(A,'checks')>0),('none',g(A,'checks')==0),('value of the child known',g(A,'known')>0),('unknown',g(A,'known')==0),('child entry says good',(g(A,'cb')==2)&(g(A,'cs')>0)),('child entry says bad',(g(A,'cb')==1)&(g(A,'cs')<=0)),('expected cut node',g(A,'cut')==1),('expected all node',g(A,'cut')==0),('was on the main line',g(A,'pv')==1),('node has an entry, says low',(g(A,'ttb')==2)),('after a null move',g(A,'null')==1)):
        print(f'     {nm:30s} {100*s.mean():5.1f}% of moves, {100*R[s].sum()/R.sum():5.1f}% of right, {1000*R[s].mean():.2f} right a thousand; of survivors right {100*R[s&W].mean():.0f}%')
B=(.01,.02,.03,.04,.06,.1)
def kept(s,R): o=np.argsort(-s); c=R[o].cumsum()/R.sum(); return ' '.join('%5.1f'%(100*c[int(b*len(s))-1]) for b in B)
print('\nright ones found (%) at asked share',B)
for b,A in D.items():
    te=g(A,'root')%2==0; R=right(A)
    for nm,s in (('static',g(A,'sem')),('static + gain',g(A,'sem')+g(A,'g1')),('caaf166b',np.where(ok(A),gate(A),-1e6))): print(f'{b:4d}k {nm:16s}',kept(s[te],R[te]))
S={'now':'depth F sem g1 esc att see'.split()}; S['+ node']=S['now']+'cut imp ttd ttb tts pv null ttm best idx'.split(); S['+ hist, other gains']=S['+ node']+'hist mean ft cont bad'.split(); S['+ reply check']=S['+ hist, other gains']+['checks']; S['+ child entry']=S['+ reply check']+'known cb cd cs'.split(); S['+ iteration']=S['+ child entry']+['rootd','ply']
def X(A,c): return A[:,[I[n] for n in c]]
for nm,c in S.items():
    for tr in (25,100):
        if tr==25 and nm not in('now','+ iteration'): continue
        A=D[tr]; t=g(A,'root')%2==1; m=G(max_iter=200,learning_rate=.07,max_leaf_nodes=24,min_samples_leaf=150,l2_regularization=1).fit(X(A,c)[t],right(A)[t])
        for b in (25,100,300):
            A=D[b]; te=g(A,'root')%2==0; print(f'trees fitted at {tr}k, read at {b:3d}k  {nm:22s}',kept(m.predict_proba(X(A,c)[te])[:,1],right(A)[te]),flush=True)
# keep without asking: share of kept that is right, at the number kept by gate + question
A=D[100]; R=right(A); W=g(A,'w')==1; p=ok(A)&(gate(A)>10); k=(p&W).sum(); s=np.where(ok(A),gate(A),-1e6); o=np.argsort(-s)[:k]
print(f'\n100k: gate + question keeps {k}, right {100*R[p&W].mean():.0f}%; gate alone, as many kept: right {100*R[o].mean():.0f}%, survive {100*W[o].mean():.0f}%')
for q in (1,2,3): z=g(A,'depth')==q; k=(p&W&z).sum(); o=np.argsort(-np.where(z,s,-1e7))[:k]; print(f'   depth {q}: {k} kept, right {100*R[p&W&z].mean():.0f}% against {100*R[o].mean():.0f}%')
