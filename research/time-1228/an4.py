# one-clock test of the fixed tilts, with the score scale fitted by phase
S2_=open('an2.py').read();i=S2_.index("# 1. what each doubling");j=S2_.index("# 2. one clock");k_=S2_.index("r=sim(hstop(price0/50))")
b3=open('an3.py').read();h=b3[b3.index("def hs(x"):b3.index("tab={}")]
pre=S2_[:i];code=S2_[j:k_]
exec(pre);
print('score scale by own turn number (fit of the game result on the score shown):')
for lo,hi in((0,10),(10,20),(20,35),(35,55),(55,300)):
    x=np.array([(max(-1500,min(1500,100*r['sc'])),r['res']) for r in R if r['sc'] is not None and lo<=r['n']<hi]);v=[(np.mean((1/(1+np.exp(-x[:,0]/s))-x[:,1])**2),s) for s in range(60,900,20)];m=min(v)
    print(' ',lo,hi,len(x),'scale',m[1],'mean draw rate %.2f'%np.mean(x[:,1]==.5),'equal within noise',[s for e,s in v if e<m[0]+.0015][::40] ,[s for e,s in v if e<m[0]+.0015][-1:])
exec(code+h)
n_=np.array([r['n'] for r in R])
def setscale(f):
    for p,r in zip(P,R):
        J=r['J']
        if not J: continue
        s=f(r);e=lambda c:1/(1+math.exp(-max(-6000,min(6000,c))/s));M={m:(e(v[0])+e(v[1]))/2 for m,v in J.items()};t=max(M.values());lo=min(M.values());p['L']=np.array([t-M.get(m,lo) for m in p['mv']])
for name,f in(('one scale 160',lambda r:160),('100 early to 300 late',lambda r:min(300,100+3.3*r['n'])),('late losses halved after turn 40 (harsh)',None)):
    setscale(f or (lambda r:160))
    if f is None:
        for p,r in zip(P,R):
            if r['n']>=40: p['L']=p['L']/2
    T=sim(tstop);base=T[:3];B0=T[0].mean();print('==',name,'| today loss %.3f'%(100*T[1].mean()))
    for c in(-.3,.3,.6,1.):
        lo,hi=.3,3
        for _ in range(12):
            m=math.sqrt(lo*hi);r=sim(hs(m,1,1,c))
            if r[0].mean()>B0: hi=m
            else: lo=m
        show('tilt %.1f x%.2f clock left %.0f'%(c,m,r[3]),r)
        if name[0]=='o':
            for lo_,hi_ in((0,10),(10,20),(20,35),(35,55),(55,300)):
                z=(n_>=lo_)&(n_<hi_);print('      turns %d-%d (%d): nodes %.0f -> %.0f, loss %.3f -> %.3f'%(lo_,hi_,z.sum(),T[0][z].mean(),r[0][z].mean(),100*T[1][z].mean(),100*r[1][z].mean()))
