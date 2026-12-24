from held import *
for p in ('data3/a','data3/m'):
    s=Set(p); a=np.ones(len(s.d),bool); n0,q0=s.nm(s.raw); wt=s.wt
    f=s.f; c=f['cut']*2240; rng=np.random.default_rng(1)
    def show(t,rr):
        q,o=s.equal(rr,a,n0[a].sum()); eq=s.nm(rr+o); T=pd.DataFrame(dict(g=s.g,q=eq[1],b=q0)).groupby('g').sum().values
        bs=[(lambda t:t[0]/t[1]-1)(T[rng.integers(0,len(T),len(T))].sum(0))*100 for _ in range(500)]
        print(p,'%-34s offset %+.2f misses %+.1f%% [%+.0f,%+.0f]'%(t,o/1024,100*(q/q0.sum()-1),*np.percentile(bs,[2.5,97.5])))
        return rr+o
    m=lambda x:np.average(x,weights=wt)
    r3=show('no cut term',s.raw-c)
    show('no cut, no history term',s.raw-c+f['history']*1040); show('cut half',s.raw-c/2)
    show('cut at random',s.raw-c+(rng.random(len(c))<m(f['cut']))*2240.); show('history at random',s.raw+(f['history']-(rng.random(len(c))<m(f['history'])))*1040)
    show('was PV at random',s.raw+(f['waspv']-(rng.random(len(c))<m(f['waspv'])))*1024);show('child eval at random',s.raw+(f['near']-(rng.random(len(c))<m(f['near'])))*1056)
    k=np.array([-2499,0,0,0]); show('form 2',formula(s,2,np.array([3469,-1929,-1303,631])))
    show('form 2 slopes, no centring',s.raw-terms(s,list(TODAY))+sum(v*1024*f[x] for x,v in FIN[2][1].items()))
    # where the change goes: mean reduction by depth band and node type
    for nm,rr in (('today',s.raw),('no cut',r3),('form 2',formula(s,2,np.array([3469,-1929,-1303,631])))):
        r=np.clip((rr+512)//1024,0,s.cap); print(nm,[(k,b,round(np.average(r[z],weights=wt[z]),2)) for k,km in (('cut',s.d.cut==1),('pv',s.d.pv==1),('all',(s.d.cut==0)&(s.d.pv==0))) for b,z in (('3-5',km&(s.d.depth<6)),('6-8',km&(s.d.depth>5)&(s.d.depth<9)),('9+',km&(s.d.depth>8)))])
