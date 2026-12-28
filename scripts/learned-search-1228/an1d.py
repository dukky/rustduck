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
quiet=np.where((abs(q-sc)<20)&(K[:,7]==0)&(K[:,8]==0))[0]; sl=np.polyfit(cor,y,1); sq=np.polyfit(cor[quiet],y[quiet],1)
print('nodes',len(y),'lines',g.max()+1,'quiet',len(quiet),'sd error %.0f correction %.0f; slope of error on correction %.2f, quiet nodes %.2f; r2 quiet %.1f%%'%(y.std(),cor.std(),sl[0],sq[0],100*np.corrcoef(cor[quiet],y[quiet])[0,1]**2))
cap=np.c_[b,K[:,7:11],tt]; pc=s1(cap,None); show('b+table+static captures (no search)',pc,pc)
pi=stacked(cap,E,y,g); show('  +inner numbers',pi,pc); show('  +inner shuffled',stacked(cap,shuf(E,a[:,0]),y,g),pc); po=s1(cap,St); show('  +own statistics',po,pc); show('  +foreign',s1(cap,Fo),pc)
print('quiet nodes'); show('  +inner',pi,pc,quiet); show('  +own',po,pc,quiet)
pt=s1(full,None); pj=stacked(full,E,y,g); print('quiet nodes, qsearch known'); show('  +inner',pj,pt,quiet)
