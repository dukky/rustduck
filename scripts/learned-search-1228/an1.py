from lib import *
H,F,A=load('e','l'); kind=np.array([h[0] for h in H]); print('events',{k:int((kind==k).sum()) for k in 'NMS'},flush=True)
FR=1
def part(k):
    i=np.where(kind==k)[0]; r=np.random.default_rng(1); global FR
    if k=='M':  # every big miss, and a sample of the rest, which then count for more
        pos=np.array([H[j][-2]=='1' or H[j][-4]=='1' for j in i]); a,b=i[pos],i[~pos]; FR=min(1,45000/len(b)); b=r.choice(b,int(FR*len(b)),replace=False); i=np.sort(np.r_[a,b]); print('big misses',len(a))
        for j in b: H[j][1]=str(float(H[j][1])/FR)
    elif len(i)>50000: i=np.sort(r.choice(i,50000,replace=False))
    return np.array([[float(x) for x in H[j][1:]] for j in i]),[F[j] for j in i],[A[j] for j in i]
c=np.clip
def report(name,y,g,B,arms,binary,extra=None):
    P={n:stacked(B if b is None else b,E() if callable(E) else E,y,g,binary) for n,(b,E) in arms.items()}; b0=P['base']
    print(f'== {name}: n {len(y)} mean {y.mean():.3f}'); 
    for n,p in P.items(): print(f'  {n:26s} explained {100*r2(y,p):5.1f}%  gain '+(ci(lambda i:r2(y[i],p[i])-r2(y[i],b0[i]),g) if n!='base' else '')+(extra(p,b0) if extra else ''),flush=True)
def mk(pre,Ap,b,w2):
    a=acts(pre,Ap,0); r={'parent':(expand(a,False),a[:,49:])}
    E=expand(a); k=a[:,0]
    if w2:
        d=acts(pre,Ap,1); E=np.c_[E,expand(d)]; k=k*10+d[:,0]; return E,np.c_[expand(a,True,False),expand(d,True,False)],np.c_[expand(a,False),expand(d,False)],k
    return E,expand(a,True,False),expand(a,False),k
which=sys.argv[1]
if which=='N':
    X,f,Ap=part('N'); ok=(np.abs(X[:,-10:]).max(1)<2500); X=X[ok]; f=[f[i] for i in np.where(ok)[0]]; Ap=[Ap[i] for i in np.where(ok)[0]]
    ev,d,al,be,se,raw,ce,im,p2,cut,pv,an,ply,hm,has,ts,td,tb,tp,line=X[:,:20].T; q=X[:,23]; v10=X[:,-1]; g=groups(line); fl=(X[:,22]>0)
    B=np.c_[d,be-se,se,abs(se),raw,ce-raw,abs(ce-raw),im,p2,cut,pv,ply,hm,has,np.where(has>0,ts-se,0),np.where(has>0,td,-1),tb,tp,se-ce,fenf(f)]
    E,Pj,In,k=mk('e',Ap,B,False)
    arms={'base':(None,None),'+layers':(None,In),'+layers+acc':(None,E),'+shuffled':(None,shuf(E,k)),'+qsearch (hand)':(np.c_[B,q-se],None)}
    report('a1 signed error, cp (clip 300)',c(v10-se,-300,300),g,B,arms,False)
    report('a2 size, ln(1+|error|)',np.log1p(abs(v10-se)),g,B,arms,False)
if which=='M':
    X,f,Ap=part('M'); ev,d,al,red,se,ce,im,cut,pv,ply,idx,qh,ch,ph,ex,gc,cv,sc,sp,ht,tp,s0,line=X[:,:23].T; n=X[:,-1]; f_,f50,gg,g50=X[:,-5:-1].T; g=groups(line)
    print('missed at all %.3f, by 50+ %.4f; deeper %.3f %.4f'%tuple((ev*z).sum()/ev.sum() for z in (f_,f50,gg,g50)))
    B=np.c_[d,red,al-se,se,se-ce,im,cut,pv,ply,idx,qh,ch,ph,ex,gc,np.where(gc>0,0,cv-al),np.where(gc>0,0,cv-se),sc-al,np.log1p(sp),ht,tp,s0,fenf(f)]
    E,Pj,In,k=mk('e',Ap,B,True); bins.clear(); key=(d*20+red).astype(int); cost=np.array([n[key==i].mean() if (key==i).any() else 1 for i in range(key.max()+1)])[key]
    tree=48e6*6
    def caught(y,frac):
        def h(p,i=None):
            i=np.arange(len(y)) if i is None else i; o=i[np.argsort(-(p[i]/cost[i]),kind='stable')]; t=tree*len(i)/len(y); cn=np.cumsum(ev[o]*n[o]); return np.interp(frac*t,cn,np.cumsum(ev[o]*y[o])/(ev[i]*y[i]).sum())
        return h
    arms={'base':(None,None),'+layers':(None,In),'+layers+acc':(None,E),'+shuffled':(None,lambda:shuf(E,k))}
    for nm,y in(('b1 miss of 50+ at full depth',f50),('b2 miss of 50+ two plies deeper',g50)):
        if nm[1]=='2': arms={'base':(None,None),'+layers+acc':(None,E)}
        h=caught(y,.05); h1=caught(y,.10)
        report(nm,y,g,B,arms,True,lambda p,b:f' | caught at 5% nodes {100*h(p):.1f}% (10%: {100*h1(p):.1f}%) gain '+ci(lambda i:h(p,i)-h(b,i),g,200))
if which=='S':
    X,f,Ap=part('S'); ev,d,al,be,se,ce,im,cut,pv,ply,has,ts,td,tb,tp,tc,hh,ch,s0,s1,nq,kl,line=X[:,:23].T; e,ec,chk,v,half,full,n=X[:,23:30].T; g=groups(line)
    B=np.c_[d,be-se,se,se-ce,im,cut,pv,ply,ts-se,ts-be,td-d,tb,tp,tc,hh,ch,s0,s1,nq,kl,np.where(chk>0,0,ec-se),fenf(f)]
    E,Pj,In,k=mk('e',Ap,B,True); bins.clear()
    report('c table move singular',full,g,B,{'base':(None,None),'+layers':(None,In),'+layers+acc':(None,E),'+shuffled':(None,lambda:shuf(E,k)),'+half-depth check (today)':(np.c_[B,half],None)},True)
