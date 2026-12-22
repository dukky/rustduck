import json,glob,sys,random,collections
NM="LMR_LESS LMR_MORE VERIFY IIR RFP RAZOR NMP PROBCUT QPRUNE CAPSEE TTCUT MULTICUT SE_EXT SE_NEG ORDER EDGE_UP EDGE_DN KILLERS".split()
D={}
for f in glob.glob(sys.argv[1]):
    for l in open(f):
        r=json.loads(l); D[r['k']]=r
print('positions',len(D),collections.Counter(r['kind'] for r in D.values()))
def gap(r,m):
    if m is None: return None
    d=r['ms'][-1]
    return 0 if m==d else max(0,min(200,r['vals'].get(d,0)-r['vals'].get(m,0)))
late=[r for r in D.values() if r['kind']=='late' and gap(r,r['ms'][1])>=15]
stab=[r for r in D.values() if r['kind']=='stable']
stE=[r for r in stab if any(t.startswith('ev') for t in r['R'])]
N=len(D); print('late confirmed',len(late),'%.1f%%'%(100*len(late)/N),'stable',len(stab),'%.1f%%'%(100*len(stab)/N),'with events',len(stE))
rng=random.Random(1); BS=2000
def boot(xs,f,q=.95):
    v=sorted(f([xs[rng.randrange(len(xs))] for _ in xs]) for _ in range(BS)); a=(1-q)/2
    return v[int(a*BS)],v[int((1-a)*BS)-1]
ok=lambda r,m:m==r['ms'][-1]
# noise: neutral chaos
for nm,S in (('late',late),('stable',stab)):
    print(nm,'neutral noise right at 100/150/200k:',*['%.3f'%(sum(ok(r,r['R'][f'noise{s}'][0][j]) for r in S for s in range(1,13))/12/max(1,len(S))) for j in range(3)],
      'unperturbed:',*['%.3f'%(sum(ok(r,r['ms'][j]) for r in S)/max(1,len(S))) for j in (1,2,3)])
wl,ws=len(late)/N,len(stab)/N
def evs(r,cls,b): return [v for t,v in r['R'].items() if t.startswith('ev') and int(t[2:].split('.')[0]) in cls and int(t.split('.')[1]) in b]
def rate(S,cls,b,good):
    """per position mean over events and the checkpoints; None if none"""
    o=[]
    for r in S:
        e=evs(r,cls,b)
        if e: o.append(sum((ok(r,m)==good) for v in e for m in v[0])/(3*len(e)))
        else: o.append(None)
    return o
def m(x):
    x=[y for y in x if y is not None]; return sum(x)/len(x) if x else float('nan')
for bn,b in (('d<=6',(0,)),('d7-8',(1,)),('d>=9',(2,)),('d>=7',(1,2))):
    cl,cs=rate(late,(15,16),b,True),rate(stE,(15,16),b,False)
    print(f'\n== {bn}: single event; control edge+-1: recover {m(cl):.3f} mistake {m(cs):.3f}')
    print(f'{"class":10s} recov  mist   chg   net-control per 1000 positions (95%) [99.6%]')
    for c in list(range(15))+[17,15,16]:
        l,s=rate(late,(c,),b,True),rate(stE,(c,),b,False)
        P=[('l',a,x) for a,x in zip(l,cl) if a is not None and x is not None]; Q=[('s',a,x) for a,x in zip(s,cs) if a is not None and x is not None]
        if len(P)<10: continue
        f=lambda p,q:1000*(wl*sum(a-x for _,a,x in p)/len(p)-ws*(sum(a-x for _,a,x in q)/len(q) if q else 0))
        v=sorted(f([rng.choice(P) for _ in P],[rng.choice(Q) for _ in Q]) for _ in range(BS))
        E=[e for r in late+stE for e in evs(r,(c,),b)]
        print(f'{NM[c]:10s} {m(l):.3f} {m(s):.3f} {sum(e[1] for e in E)/len(E):.2f} {f(P,Q):+6.2f} ({v[50]:+.2f},{v[1949]:+.2f}) [{v[4]:+.2f},{v[1995]:+.2f}] n={len(P)},{len(Q)}')
print('\n== policies over all positions: agreement with the 2M move and mean regret (cp, cap 200), minus mean of all neutral runs (12 noise, 3 random +-1 edge)')
A=list(D.values())
def pol(r,t,j,k):
    m_=r['R'][t][0][j]; return (ok(r,m_) if k==0 else -(gap(r,m_) or 0))
def d(r,t,k): return sum(pol(r,t,j,k) for j in range(3))/3-sum(pol(r,f'noise{s}',j,k) for s in range(1,13) for j in range(3))/36
def d(r,t,k,_c=None):
    ref=[u for u in ['edge1','edge2','edge3']+[f'noise{s}' for s in range(1,13)] if u!=t]
    return sum(pol(r,t,j,k) for j in range(3))/3-sum(pol(r,u,j,k) for u in ref for j in range(3))/3/len(ref)
print('noise mean agree',*['%.3f'%(sum(pol(r,f'noise{s}',j,0) for r in A for s in range(1,13))/12/N) for j in range(3)],'regret %.2f'%(-sum(pol(r,f'noise{s}',j,1) for r in A for s in range(1,13) for j in range(3))/36/N))
for t in [f'pol{c}' for c in range(15)]+['edge1','edge2','edge3']+[f'noise{s}' for s in range(1,13)]:
    x0=[d(r,t,0) for r in A];x1=[d(r,t,1) for r in A]
    mean=lambda x:sum(x)/len(x)
    n=NM[int(t[3:])] if t.startswith('pol') else t
    dep=sum(r['R'][t][3]-sum(r['R'][f'noise{s}'][3] for s in range(1,13))/12 for r in A)/N
    print(f'{n:10s} agree {100*mean(x0):+.2f}% (99.6%% {100*boot(x0,mean,.996)[0]:+.2f},{100*boot(x0,mean,.996)[1]:+.2f})  regret gain {mean(x1):+.2f} cp (99.6%% {boot(x1,mean,.996)[0]:+.2f},{boot(x1,mean,.996)[1]:+.2f})  depth {dep:+.2f}'.replace('%%','%'))
