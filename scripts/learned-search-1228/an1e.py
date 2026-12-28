from lib import *
H,F,A=load('f','fl'); X=np.array([[float(x) for x in h[1:]] for h in H]); assert X.shape[1]==94+62+4+6,X.shape
ok=(np.abs(X[:,-10:]).max(1)<2500)&(X[:,31+62:31+124].any(1)); ix=np.where(ok)[0]; X=X[ok]; F=[F[i] for i in ix]; A=[A[i] for i in ix]
ev,d,al,be,se,raw,ce,im,p2,cut,pv,an,ply,hm,has,ts,td,tb,tp,nodes=X[:,:20].T; K=X[:,20:31]; St=X[:,31:93]; Fo=X[:,93:155]; line=X[:,155]; q=X[:,159]; v=X[:,-1]; g=groups(line)
sc,cor=K[:,0],K[:,1]; y=np.clip(v-sc,-300,300); m=fenf(F); a=acts('f',A,0); E=expand(a)
ctx=np.c_[sc,abs(sc),d,ply,hm,np.log(nodes),m,pv]; b=np.c_[ctx,K[:,1:7]]; st=np.c_[b,K[:,7:11],q-sc]; tt=np.c_[has,np.where(has>0,ts-sc,0),np.where(has>0,td,-1),tb,tp]; full=np.c_[st,tt]
s1=lambda B,E:stacked(B,E,y,g,raw=True)
def show(n,p,q,i0=None):
    i0=np.arange(len(y)) if i0 is None else i0; mk=np.zeros(len(y),bool); mk[i0]=1
    print(f'{n:44s} {100*r2(y,p,mk):5.1f}%  gain {ci(lambda i:r2(y[i][mk[i]],p[i][mk[i]])-r2(y[i][mk[i]],q[i][mk[i]]),g)}',flush=True)

def ev(x): return np.concatenate([np.loadtxt(f'd{x}b{k}.txt') for k in range(6)]),np.concatenate([np.loadtxt(f'd{x}a{k}.txt') for k in range(6)])
def report(name,y,B,arms,binary=False,ref=None,g=g,extra=None):
    P={n:stacked(B if b is None else b,E,y,g,binary,raw=(E is None or E.shape[1]<100)) for n,(b,E) in arms.items()}; r=P[ref or list(P)[0]]
    print(f'== {name}: n {len(y)} mean {y.mean():.3f}')
    for n,p in P.items(): print(f'  {n:34s} {100*r2(y,p):5.1f}%  gain {ci(lambda i:r2(y[i],p[i])-r2(y[i],r[i]),g)}'+(extra(p,r) if extra else ''),flush=True)
print('correction as applied, all nodes: mean error %+.0f, mean correction %+.1f, sd %.0f / %.0f, slope %.2f'%(y.mean(),cor.mean(),y.std(),cor.std(),np.polyfit(cor,y,1)[0]))
raw_=np.clip(v-sc,-300,300)
for n,mm in(('all',d>0),('quiet (no capture, |qsearch-static|<20)',(abs(q-sc)<20)&(K[:,7]==0)&(K[:,8]==0)),('qsearch-static>20',q-sc>20),('own capture none, rest',(q-sc<=20)&~((abs(q-sc)<20)&(K[:,7]==0)&(K[:,8]==0)))):
    e=raw_[mm]; c=cor[mm]; print(f'   {n:42s} n {mm.sum():6d} mean error {e.mean():+5.0f} | explained about the mean {100*(1-((e-c)**2).sum()/((e-e.mean())**2).sum()):6.1f}%, offset removed {100*(1-np.var(e-c)/np.var(e)):5.1f}%, against zero {100*(1-((e-c)**2).sum()/(e**2).sum()):5.1f}%')
b1,b0=ev('f'); df=abs(b0[ix,0]-raw); lab=X[:,156]; print("static differs from the search log in %.2f%%, from the label run in %.2f%%"%(100*(df>1).mean(),100*(abs(b0[ix,0]-lab)>1).mean())); D=b1[ix,0]-b0[ix,0]; print('two nets: sd of the difference %.0f, correlation %.3f'%(D.std(),np.corrcoef(b1[ix,0],raw)[0,1]))
dd=np.c_[D,abs(D)]; sh=shuf(dd,np.minimum(d,8))
arms={'base (qsearch, table, captures)':(None,None),'+own statistics':(None,St),'+inner numbers':(None,E),'+two nets':(None,dd),'+two nets, other position':(None,sh)}
report('signed error',y,full,arms)
report('error above +100',(y>100)*1.,full,arms,True)
report('error below -100',(y<-100)*1.,full,arms,True)
report('change from depth 4 to 10, ln(1+cp)',np.log1p(abs(v-X[:,-5])),full,arms)
t2=stacked(E,None,D,g,raw=False); print('can the inner numbers forecast the difference (signed)? %.1f%%'%(100*r2(D,t2)),flush=True)
t2=stacked(E,None,np.log1p(abs(D)),g,raw=False); print('its size? %.1f%%'%(100*r2(np.log1p(abs(D)),t2)),flush=True)
