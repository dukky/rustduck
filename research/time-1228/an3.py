src=open('an.py').read();i=src.index("show('PLANTED today x2");exec(src[:i])
j=src.index("rows=[(i,k)");e=src.index("res={}\nfor n,c in G");exec(src[j:e])
import os
# 1. what each doubling is worth
def ci(d,sc=100):
    s=np.array([d[q].sum() for q in idx]);c=np.array([len(q) for q in idx]);b=[]
    for _ in range(2000):
        z=rng.integers(0,len(s),len(s));b.append(s[z].sum()/c[z].sum())
    return '%+.3f [%+.3f, %+.3f]'%(sc*d.mean(),*(sc*np.percentile(b,[2.5,97.5])))
at=lambda p,n:max([q for q in range(len(p['n'])) if p['n'][q]<=n],default=0)
print('doubling: gain in points a turn | turns changed, better, worse % | points won, points lost | Elo a game')
for a in(25e3,50e3,1e5,2e5,4e5):
    d=np.array([p['L'][at(p,a)]-p['L'][at(p,2*a)] for p in P]);c=np.mean([p['mv'][at(p,a)]!=p['mv'][at(p,2*a)] for p in P])
    print('%4dk-%4dk %s | %.1f %.1f %.1f | %.3f %.3f | %s'%(a/1e3,a/500,ci(d),100*c,100*(d>0).mean(),100*(d<0).mean(),100*d[d>0].sum()/N,-100*d[d<0].sum()/N,elo(d)))
# 2. one clock for the whole game: each traced turn stands for five
clk0=np.array([json.loads('0')]*N,float);RR=[r for r in R]
for i,r in enumerate(RR): clk0[i]=r['clk']*10000
INC=np.array([r['inc']*10000 for r in RR])
games=[sorted(ii,key=lambda q:RR[q]['n']) for ii in idx]
def sim(stop):
    ns=np.zeros(N);ls=np.zeros(N);left=[]
    for ii in games:
        C=clk0[ii[0]]
        for i in ii:
            p=P[i]
            for _ in range(5):
                u=max(1,C-10);soft=max(1,min((u/20+INC[i])*1.31,u/2));hard=max(soft,min(3*soft,u*.8))
                n,k=stop(p,i,soft*NPM,min(hard*NPM,8e5));n=min(n,hard*NPM);ns[i]+=n/5;ls[i]+=p['L'][k]/5;C=C-n/NPM+INC[i]
        left.append(C)
    return ns,ls,ls,np.mean(left)
def tstop(p,i,s,h): 
    a,b=p['soft'],p['hard'];p['soft'],p['hard']=s,h;r=today(p,1);p['soft'],p['hard']=a,b;return r
def hstop(x):
    def f(p,i,s,h):
        k=[q for q in range(len(p['n'])) if FMIN<=p['n'][q]<=h] or [0];q=min(k,key=lambda q:p['LA'][q]+x*p['n'][q]);return p['n'][q],q
    return f
def qstop(Q,x):
    def f(p,i,s,h):
        for k in range(len(p['n'])):
            if p['n'][k]>h: return h,max(0,k-1)
            if p['n'][k]>=FMIN and Q[i][k]<x: return p['n'][k],k
        return h,len(p['n'])-1
    return f
T=sim(tstop);base=T[:3];B0=T[0].mean();print('ONE CLOCK A GAME. today: nodes %.0f loss %.3f clock left %.0f ms'%(B0,100*T[1].mean(),T[3]))
def srch(mk,lo,hi,it=16):
    for _ in range(it):
        m=(lo+hi)/2;r=sim(mk(m))
        if r[0].mean()>B0: lo=m
        else: hi=m
    return sim(mk(hi))
def hs(x,a,b,c):
    def f(p,i,s,h):
        st=0;mv=p['mv'];s0=s*x*math.exp(c*(p['F'][0][13]/30-.5))
        for k in range(len(p['n'])):
            if p['n'][k]>h: return h,max(0,k-1)
            st=0 if k and mv[k]!=mv[k-1] else st+1
            t=s0*(STAB[min(st,4)]/100)**a
            if p['d'][k]>=8: t*=(max(1,160-p['sh'][k])*.0075)**b
            if p['n'][k]>=t: return p['n'][k],k
        return h,len(p['n'])-1
    return f
tab={}
for a in(1,2):
    for b in(1,2,3):
        for c in(0,.3,.6):
            lo,hi=.3,5
            for _ in range(11):
                m=math.sqrt(lo*hi);r=sim(hs(m,a,b,c))
                if r[0].mean()>B0: hi=m
                else: lo=m
            tab[a,b,c]=r;show('hand '+str((a,b,c))+' x%.2f'%m,r)
out=np.zeros((2,N));ch=[]
for f in range(5):
    t=fold==f;q=min(tab,key=lambda q:(tab[q][1]+price0*tab[q][0])[~t].mean());ch.append(q)
    for z in(0,1): out[z][t]=tab[q][z][t]
show('HAND RULE, 3 constants, held out, one clock',(out[0],out[1],out[1]));print(ch)
os.chdir('..')
# repeat search as control for lucky iterations
K={(p['g'],r['n']):i for i,(p,r) in enumerate(zip(P,R))}
S2=[json.loads(l) for f in glob.glob('rep.*.jsonl') for l in open(f) if l.endswith('}\n')]
o=[]
for r in S2:
    i=K.get((r['g'],r['n']))
    if i is None: continue
    J={m:(es(v[0])+es(v[1]))/2 for m,v in r['J'].items()};t=max(J.values());it=r['it'];n2=np.array([q[2] for q in it]);L2=np.array([t-J.get(q[3],min(J.values())) for q in it]);p=P[i]
    p1=np.array([t-J.get(m,min(J.values())) for m in p['mv']]);h1=[q for q in range(len(p['n'])) if FMIN<=p['n'][q]<=p['hard']] or [0];k=min(h1,key=lambda q:p1[q]+price0/50*p['n'][q]);tn,tk=today(p,1)
    f=lambda L,n,x:L[max([q for q in range(len(n)) if n[q]<=x],default=0)]
    h2=[q for q in range(len(n2)) if FMIN<=n2[q]<=p['hard']] or [0];k2=min(h2,key=lambda q:L2[q]+price0/50*n2[q])
    o.append((p['g'],p['n'][k],p1[k],f(L2,n2,p['n'][k]),tn,p1[tk],f(L2,n2,tn),n2[k2],L2[k2],f(p1,p['n'],n2[k2])))
if o:
    o=np.array(o);print('REPEAT on %d turns with a change of move: hindsight stop at %.0f nodes, loss there %.3f; the repeat search stopped at the same nodes %.3f; today %.0f nodes %.3f, repeat %.3f; reverse: %.0f nodes %.3f -> %.3f'%(len(o),o[:,1].mean(),100*o[:,2].mean(),100*o[:,3].mean(),o[:,4].mean(),100*o[:,5].mean(),100*o[:,6].mean(),o[:,7].mean(),100*o[:,8].mean(),100*o[:,9].mean()))
    d=o[:,6]-o[:,3];u=[d[rng.integers(0,len(d),len(d))].mean()*100 for _ in range(2000)];print('   repeat: today minus transferred hindsight %.3f [%.3f, %.3f] points at %.2f of the nodes'%(100*d.mean(),*np.percentile(u,[2.5,97.5]),o[:,1].mean()/o[:,4].mean()))
print('done2')
