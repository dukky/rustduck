import json,glob,math,sys,warnings,numpy as np;warnings.filterwarnings('ignore')
from sklearn.ensemble import HistGradientBoostingRegressor as HR
rng=np.random.default_rng(1);NPM=float(sys.argv[1]) if len(sys.argv)>1 else 300.;FMIN=5000
R=[json.loads(l) for f in sorted(glob.glob('tr.*.jsonl')) for l in open(f) if l.endswith('}\n')]
R=[r for r in R if len(r['it'])>=6]
x=np.array([(max(-1500,min(1500,100*r['sc'])),r['res']) for r in R if r['sc'] is not None]);best=min((np.mean((1/(1+np.exp(-x[:,0]/s))-x[:,1])**2),s) for s in range(60,500,10));S=best[1]
es=lambda c:1/(1+math.exp(-max(-6000,min(6000,c))/S))
mx={}
for r in R: mx[r['g']]=max(mx.get(r['g'],0),r['n'])
turns=np.mean(list(mx.values()))+3
P=[]
for r in R:
    it=[i for i in r['it'] if len(i)==8]; J=r['J']
    if J:
        A={m:es(v[0]) for m,v in J.items()};B={m:es(v[1]) for m,v in J.items()}
    else: A=B={}
    ta,tb=max(A.values(),default=0),max(B.values(),default=0); M={m:(A[m]+B[m])/2 for m in A}; tm=max(M.values(),default=0)
    n=np.array([i[2] for i in it],float); L=lambda D,t:np.array([t-D.get(i[3],min(D.values())) if D else 0. for i in it])
    usable=max(1,r['clk']*10000-10);soft=max(1,min((usable/20+r['inc']*10000)*1.31,usable/2));hard=max(soft,min(3*soft,usable*.8))
    F=[]
    for k,i in enumerate(it):
        j=k
        while j and it[j-1][3]==i[3]: j-=1
        s=[max(-1500,min(1500,q[1])) for q in it[:k+1]];w=[q[3] for q in it[:k+1]]
        F.append([math.log(i[2]),k-j,math.log((n[j-1] if j else 1)/i[2]),sum(a!=b for a,b in zip(w[1:],w))+0.,sum(a!=b for a,b in zip(w[-5:],w[-4:])),i[4]/i[6],i[5]/max(1,i[4]),
          s[-1]-s[-2] if k else 0,s[-1]-s[max(0,k-3)],max(s[-4:])-min(s[-4:]),es(s[-1])*(1-es(s[-1])),s[-1],r['pc'],r['n'],r['clk'],math.log(i[2]/n[k-1]) if k else 1,i[7],math.log(i[2]/(soft*NPM))])
    P.append(dict(g=r['g'],n=n,mv=[i[3] for i in it],LA=L(A,ta),LB=L(B,tb),L=L(M,tm),soft=soft*NPM,hard=min(hard*NPM,8e5),s=[i[1] for i in it],sh=[int(i[4]*100/i[6]) for i in it],F=np.array(F),d=[i[0] for i in it]))
N=len(P);gid=np.array([p['g'] for p in P]);ug=np.unique(gid)
print('turns',N,'games',len(ug),'own turns a game %.1f'%turns,'score scale',S,'turns with >1 move held %.2f'%np.mean([len(r['J'])>0 for r in R]))
def end(p,k,want=None):  # stop after iteration k; None = never: hard abort
    if k is None: 
        k=max([q for q in range(len(p['n'])) if p['n'][q]<=p['hard']],default=0);return p['hard'],k
    return p['n'][k],k
STAB=[150,120,100,85,70]
def today(p,m,stab=1,drop=1,node=1):
    st=0;mv=p['mv'];hard=min(p['hard']*max(1,m),8e5)
    for k in range(len(p['n'])):
        if p['n'][k]>hard: return hard,max(0,k-1)
        st=0 if k and mv[k]!=mv[k-1] else st+1
        t=p['soft']*m*(STAB[min(st,4)]/100 if stab else 1)
        if drop and p['d'][k]>=4 and k and p['s'][k]<p['s'][k-1]-40: t*=1.25
        if node and p['d'][k]>=8: t*=max(0,160-p['sh'][k])*.75/100*1
        if p['n'][k]>=t: return p['n'][k],k
    return hard,len(p['n'])-1
def price(p,q,lam):
    for k in range(len(p['n'])):
        if p['n'][k]>p['hard']: return p['hard'],max(0,k-1)
        if p['n'][k]>=FMIN and q[k]<lam: return p['n'][k],k
    return p['hard'],len(p['n'])-1
def ev(f): 
    r=[f(p,i) for i,p in enumerate(P)];return np.array([a for a,_ in r]),np.array([p['L'][k] for p,(_,k) in zip(P,r)]),np.array([p['LB'][k] for p,(_,k) in zip(P,r)])
def match(f,target,lo,hi,it=45):  # spend falls with x
    for _ in range(it):
        m=math.sqrt(lo*hi)
        if ev(lambda p,i:f(p,i,m))[0].mean()>target: lo=m
        else: hi=m
    return ev(lambda p,i:f(p,i,hi)),hi
base=ev(lambda p,i:today(p,1));B0=base[0].mean()
sw={m:ev(lambda p,i:today(p,m)) for m in(.25,.5,.7,1.4,2.)}
print('games with interval; scale: a doubling is 76 in play');print('today: nodes %.0f loss %.3f points a turn'%(B0,100*base[1].mean()),'| by budget',{m:(int(v[0].mean()),round(100*v[1].mean(),3)) for m,v in sw.items()})
price0=(sw[.7][1].mean()-sw[1.4][1].mean())/(sw[1.4][0].mean()-sw[.7][0].mean())
idx=[np.where(gid==g)[0] for g in ug]
def elo(d): 
    s=np.array([d[i].sum() for i in idx]);c=np.array([len(i) for i in idx]);b=[]
    for _ in range(3000):
        j=rng.integers(0,len(s),len(s));b.append(s[j].sum()/c[j].sum())
    f=turns*695;return '%+.1f [%+.1f, %+.1f]'%(f*d.mean(),*(f*np.percentile(b,[2.5,97.5])))
def show(n,r,w=1,adj=True):
    d=base[w]-r[w]
    if adj: d=d-price0*(r[0]-base[0])
    print('%-46s nodes %7.0f loss %.3f  Elo a game %s'%(n,r[0].mean(),100*r[w].mean(),elo(d)),flush=True)
show('PLANTED today x2 nodes (known ~76 a doubling)',ev(lambda p,i:today(p,2*1.0)),adj=False);show('today x0.5',sw[.5],adj=False)
for n,a in(('today without node share',(1,1,0)),('today without score drop',(1,0,1)),('today without stability',(0,1,1)),('clock only',(0,0,0))):
    show(n,match(lambda p,i,x:today(p,1/x,*a),B0,.2,5)[0])
fx=lambda p,i,x:price(p,1/np.maximum(p['n'],1),x)
show('fixed nodes every turn',match(fx,B0,1e-7,1e-3)[0])
# (a) hindsight on A, valued on B
def hind(p,key,x):
    k=[q for q in range(len(p['n'])) if FMIN<=p['n'][q]<=p['hard']] or [0]
    q=min(k,key=lambda q:p[key][q]+x*p['n'][q]);return p['n'][q],q
r=match(lambda p,i,x:hind(p,'LA',x),B0,1e-14,1e-4)[0];show('(a) hindsight, chosen on A valued on B',r,2)
r=match(lambda p,i,x:hind(p,'LA',x),B0/2,1e-14,1e-4)[0];show('    same at half the nodes, no time credit',r,2,False)
r=match(lambda p,i,x:hind(p,'L',x),B0,1e-14,1e-4)[0];show('    hindsight chosen and valued on both',r)
# (b)
rows=[(i,k) for i,p in enumerate(P) for k in range(3,len(p['n'])) if p['n'][k]>=FMIN*.6 and p['n'][k]*1.5<=8e5]
I=np.array([a for a,_ in rows]);X=np.array([P[i]['F'][k] for i,k in rows])
def later(p,k,m): 
    e=max(q for q in range(len(p['n'])) if p['n'][q]<=max(p['n'][k],m*p['n'][k]));return e
Y=[];C=[]
for i,k in rows:
    p=P[i];e=later(p,k,2.);Y.append(p['L'][k]-p['L'][e]);C.append(p['n'][k])
Y=np.array(Y);C=np.array(C);fold=np.array([hash(int(g))%5 for g in gid]);fr=fold[I]
def fit(cols,Xx=None,seeds=3,Yy=None):
    Z=(X if Xx is None else Xx)[:,cols];t=Y if Yy is None else Yy;q=np.zeros(len(Z))
    for f in range(5):
        for s in range(seeds): 
            a=fr!=f;q[~a]+=HR(max_iter=150,learning_rate=.04,max_leaf_nodes=8,min_samples_leaf=100,l2_regularization=5,random_state=s,max_features=.5).fit(Z[a],t[a]).predict(Z[~a])/seeds
    return q
def mat(q,per=True):
    Q=[np.full(len(p['n']),1e9) for p in P]
    for (i,k),v in zip(rows,q): Q[i][k]=v/(P[i]['n'][k] if per else 1)
    for i,p in enumerate(P):
        for k in range(1,len(p['n'])):
            if p['n'][k]*1.5>8e5: Q[i][k]=Q[i][k-1]
    return Q
def thr(Q,target=None,lam=None):
    f=lambda x:ev(lambda p,i:price(p,Q[i],x))
    if lam is not None: return f(lam)
    v=np.concatenate([a[a<1e8] for a in Q]);lo,hi=v.min()-1e-12,v.max()+1e-12
    for _ in range(34):
        m=(lo+hi)/2
        if f(m)[0].mean()>target: lo=m
        else: hi=m
    return f(hi)
def pol(q): return thr(mat(q),B0)
def dyn(cols,Xx=None,lamk=1.,rounds=3):  # optimal stopping: value of going on under the rule's own later stops, net of the price of time
    lam=price0*lamk; q=fit(cols,Xx,1); Q=[a*P[i]['n']-lam*P[i]['n'] for i,a in enumerate(mat(q))]
    for _ in range(rounds):
        Yd=np.zeros(len(rows))
        for a,(i,k) in enumerate(rows):
            p=P[i];e=k+1 if k+1<len(p['n']) else k
            while e+1<len(p['n']) and p['n'][e]<=p['hard'] and Q[i][e]>0: e+=1
            if p['n'][e]>p['hard']: L1=p['L'][max(k,e-1)];n1=max(p['hard'],p['n'][k])
            else: L1=p['L'][e];n1=p['n'][e]
            Yd[a]=p['L'][k]-L1-lam*(n1-p['n'][k])
        q=fit(cols,Xx,2,Yd);Q=mat(q,False)
    return Q
allc=list(range(18));G={'nodes, phase, clock only':[0,12,13,14,17],'+ stability':[0,12,13,14,17,1,2,3,4],'+ stability, node share':[0,12,13,14,17,1,2,3,4,5,6,16],'+ stability, share, trend':[0,12,13,14,17,1,2,3,4,5,6,16,7,8,9],'all signals':allc}
res={}
for n,c in G.items(): res[n]=pol(fit(c));show('(b) '+n,res[n])
perm=np.arange(N);rng.shuffle(perm);Xs=X.copy()
for a,(i,k) in enumerate(rows):
    F=P[perm[i]]['F'];Xs[a]=F[np.argmin(abs(F[:,0]-X[a,0]))];Xs[a,0]=X[a,0];Xs[a,12:15]=X[a,12:15];Xs[a,17]=X[a,17]
show('CONTROL (b) signals shuffled between turns',pol(fit(allc,Xs)))
Xp=np.c_[X,Y+rng.normal(0,Y.std(),len(Y))];qp=fit(allc+[18],Xp)
show('PLANTED (b) all + noisy true gain',pol(qp));show('   the same at the price of time',thr(mat(qp),lam=price0))
for n,c,x in(('usual signals',G['+ stability, node share'],None),('all signals',allc,None),('CONTROL shuffled',allc,Xs),('PLANTED',allc+[18],Xp)):
    Q=dyn(c,x);show('(b) optimal stopping, '+n,thr(Q,B0));show('     at the price of time',thr(Q,lam=0.))
# hand rule: today's shape with three constants (strength of stability, of node share, tilt over the game), chosen on other games
def hr(p,x,a,b,c):
    st=0;mv=p['mv'];hard=p['hard'];s0=p['soft']*x*math.exp(c*(p['F'][0][13]/30-.5))
    for k in range(len(p['n'])):
        if p['n'][k]>hard: return hard,max(0,k-1)
        st=0 if k and mv[k]!=mv[k-1] else st+1
        t=s0*(STAB[min(st,4)]/100)**a
        if p['d'][k]>=8: t*=(max(1,160-p['sh'][k])*.0075)**b
        if p['n'][k]>=t: return p['n'][k],k
    return hard,len(p['n'])-1
tab={}
for a in(0,1,2,3):
    for b in(0,1,2,3):
        for c in(-.6,0,.6): 
            lo,hi=.2,6
            for _ in range(11):
                m=math.sqrt(lo*hi);r=ev(lambda p,i:hr(p,m,a,b,c))
                if r[0].mean()>B0: hi=m
                else: lo=m
            tab[a,b,c]=r
out=[np.zeros(N),np.zeros(N)];ch=[]
for f in range(5):
    t=fold==f;best=min(tab,key=lambda q:(tab[q][1]+price0*tab[q][0])[~t].mean());ch.append(best)
    for z in(0,1): out[z][t]=tab[best][z][t]
show('hand rule, 3 constants, held out '+str(max(set(ch),key=ch.count)),(out[0],out[1],out[1]))
print('choices',ch,'best in sample');b=min(tab,key=lambda q:(tab[q][1]+price0*tab[q][0]).mean());show('   '+str(b),tab[b])
print('difference all minus stability+share',elo(res['+ stability, node share'][1]-res['all signals'][1]-price0*(res['all signals'][0]-res['+ stability, node share'][0])))
