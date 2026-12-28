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
pb=s1(b,None); show('b',pb,pb); po=s1(b,St); pf=s1(b,Fo); show('b+own statistics (c)',po,pb); show('b+tables of another search, read here',pf,pb); show('   own beyond foreign',s1(np.c_[b,Fo],St),pf)
ps=s1(st,None); show('b+captures+qsearch',ps,pb); pso=s1(st,St); psf=s1(st,Fo); show('  +own, vs that',pso,ps); show('  +foreign, vs that',psf,ps); show('  +inner numbers, vs that',stacked(st,E,y,g),ps)
pt=s1(full,None); show('b+captures+qsearch+table entry',pt,pb); po2=s1(full,St); pf2=s1(full,Fo); show('  +own, vs that',po2,pt); show('  +foreign, vs that',pf2,pt)
bf=np.c_[full,Fo]; pff=s1(bf,St); show('  own beyond foreign (the search itself)',pff,pf2)
show('  +inner numbers, vs that',stacked(full,E,y,g),pt)
print('quiet nodes only'); show(' b',pb,pb,quiet); show(' b+captures+qsearch+table',pt,pb,quiet); show('  +own',po2,pt,quiet); show('  +foreign',pf2,pt,quiet); show('  own beyond foreign',pff,pf2,quiet)
for n,mm in(('nodes 5-20k',nodes<2e4),('20-100k',(nodes>=2e4)&(nodes<1e5)),('100-300k',(nodes>=1e5)&(nodes<3e5)),('300k-1M',nodes>=3e5),('depth 1-2',d<=2),('depth 3-4',(d>2)&(d<5)),('depth 5-6',(d>4)&(d<7)),('depth 7+',d>6)): show('  own beyond foreign, '+n,pff,pf2,np.where(mm)[0])
