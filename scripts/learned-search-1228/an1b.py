from lib import *
H,F,A=load('s','sl'); X=np.array([[float(x) for x in h[1:]] for h in H]); ok=np.abs(X[:,-10:]).max(1)<2500; ix=np.where(ok)[0]; X=X[ok]; F=[F[i] for i in ix]; A=[A[i] for i in ix]
ev,d,al,be,se,raw,ce,im,p2,cut,pv,an,ply,hm,has,ts,td,tb,tp,nodes=X[:,:20].T; K=X[:,20:31]; St=X[:,31:93]; line=X[:,93]; v=X[:,-1]; g=groups(line)
assert X.shape[1]==94+4+6,X.shape
sc,cor=K[:,0],K[:,1]; y=np.clip(v-sc,-300,300); m=fenf(F); a=acts('s',A,0)
ctx=np.c_[sc,abs(sc),d,ply,hm,np.log(nodes),m,pv]; b=np.c_[ctx,K[:,1:7]]; hand=K[:,7:11]; tt=np.c_[has,np.where(has>0,ts-sc,0),np.where(has>0,td,-1),tb,tp]; r=np.random.default_rng(3)
# statistics from another line's search of the same age and node depth
key=np.floor(np.log2(nodes)).astype(int)*20+np.minimum(d,8).astype(int); W=shuf(np.c_[St,line],key); print('nodes',len(y),'lines',g.max()+1,'same line after swap %.4f'%(W[:,-1]==line).mean()); W=W[:,:-1]
s1=lambda B,E:stacked(B,E,y,g,mlp=True,raw=True)
P={'none (context only)':s1(ctx,None),'b correction refitted':s1(b,None),'c b+statistics':s1(b,St),'d other search':s1(b,W)}
bb=P['b correction refitted']; print('a  as applied: explained %.1f%%; best single factor %.1f%%'%(100*(1-((y-cor)**2).sum()/((y-y.mean())**2).sum()),100*np.corrcoef(y,cor)[0,1]**2))
def show(n,p,q): print(f'{n:28s} {100*r2(y,p):5.1f}%  gain {ci(lambda i:r2(y[i],p[i])-r2(y[i],q[i]),g)}',flush=True)
for n,p in P.items(): show(n,p,bb)
bins_=[('nodes 5-20k',nodes<2e4),('20-100k',(nodes>=2e4)&(nodes<1e5)),('100-500k',(nodes>=1e5)&(nodes<5e5)),('500k+',nodes>=5e5)]+[(f'depth {x}-{z}',(d>=x)&(d<=z)) for x,z in((1,2),(3,4),(5,6),(7,30))]
for n,q in bins_:
    print(f'  {n:12s} n {q.sum():6d} a {100*(1-((y-cor)[q]**2).sum()/((y[q]-y[q].mean())**2).sum()):5.1f} '+' '.join(f'{k.split()[0]} {100*r2(y,p,q):5.1f}' for k,p in P.items())+'  c-b '+ci(lambda i:r2(y[i][q[i]],P['c b+statistics'][i][q[i]])-r2(y[i][q[i]],bb[i][q[i]]),g))
fam={'means by node type':list(range(0,4*6)),'path (subtree)':list(range(24,40)),'online linear':[40,41],'moves that worked':list(range(42,56)),'root':list(range(56,62))}
for n,j in fam.items(): show('b+'+n,s1(b,St[:,j]),bb)
h=np.c_[b,hand]; ph=s1(h,None); show('b+static captures (hand)',ph,bb); show('  +statistics, vs that',s1(h,St),ph)
t=np.c_[b,tt]; pt=s1(t,None); show('b+table entry',pt,bb); show('  +statistics, vs that',s1(t,St),pt)
E=expand(a); ps=P['c b+statistics']; show('b+inner numbers',stacked(b,E,y,g),bb); show('e c+inner, vs c',stacked(np.c_[b,St],E,y,g),ps)
