from final import *
import json
M=['child-','child+','static-','static+']
FIN={1:([],{'child-':-0.96,'static-':1.71,'static+':-2.19}),2:(list(TODAY),{'child-':-2.44,'child+':-1.0,'static-':2.19,'static+':-1.19}),
     3:(list(TODAY),{'child-':-1.46,'static-':1.46,'static+':-2.44,'pv':1.19,'waspv':2.19})}
def table1024(s): 
    l=lin(s); return np.round((l[:,1]*l[:,2]*1000/1940-.260)*1024)
def formula(s,k,co):
    dr,th=FIN[k]; base=s.raw-terms(s,dr) if dr else s.raw
    return base+sum(v*1024*s.f[f] for f,v in th.items())+lin(s)@co
if __name__=='__main__':
    s=Set('data3/a'); dev=devmask(s); out={}
    m1=Set('data3/m')
    print('events dev',s.hi[dev].sum(),'held-out',s.hi[~dev].sum(),'1M nodes',m1.hi.sum(),'games',len(np.unique(s.g[~dev])),len(np.unique(m1.g)))
    for k,(dr,th) in FIN.items():
        d0=formula(s,k,np.zeros(4))-s.raw       # change against today, to be centred over (depth, move number)
        co=-smooth(s,d0,dev); n0,q0=s.nm(s.raw,dev)
        rr=formula(s,k,co); q,o=s.equal(rr,dev,n0); co=co.copy(); co[0]+=o; out[k]=co.tolist()
        for nm,ss,mask in (('dev',s,dev),('held-out',s,~dev),('1M nodes',m1,np.ones(len(m1.d),bool))):
            r2=formula(ss,k,co); n,q=ss.nm(r2,mask); n0,q0=ss.nm(ss.raw,mask); q2,o2=ss.equal(r2,mask,n0)
            nn,qq=ss.nm(r2); a,b=ss.nm(ss.raw); eq=ss.nm(r2+o2)[1]
            T=pd.DataFrame(dict(g=ss.g[mask],q=eq[mask],b=b[mask])).groupby('g').sum().values; rng=np.random.default_rng(0)
            bs=[(lambda t:t[0]/t[1]-1)(T[rng.integers(0,len(T),len(T))].sum(0))*100 for _ in range(1000)]
            print('form %d %-9s as is: nodes %+.1f%% misses %+.1f%% | at equal nodes misses %+.1f%% [%+.0f, %+.0f] (offset %+.2f)'%(k,nm,100*(n/n0-1),100*(q/q0-1),100*(q2/q0-1),*np.percentile(bs,[2.5,97.5]),o2/1024))
    print({k:[round(x) for x in v] for k,v in out.items()})
    tot=[]
    for nm,ss,mask in (('held-out',s,~dev),('1M nodes',m1,np.ones(len(m1.d),bool))):
        n0,q0=ss.nm(ss.raw,mask); L=(ss.d.see.values<3)*1.; L300=(ss.d.see.values<1)*1.
        for t,rr in (('losing +1 ply',ss.raw+1024*L),('losing +2',ss.raw+2048*L),('losing 300 +2',ss.raw+2048*L300),('no cut term',ss.raw-ss.f['cut']*2240),('no cut, centred',ss.raw-ss.center(ss.f['cut'])*2240),('no history',ss.raw+ss.f['history']*1040),('no history, centred',ss.raw+ss.center(ss.f['history'])*1040),('uniform +.25',ss.raw+256),('uniform -.25',ss.raw-256),('form 2 + losing 1',formula(ss,2,np.array(out[2]))+1024*L)):
            n,q=ss.nm(rr,mask); q2,o2=ss.equal(rr,mask,n0); print('%-9s %-20s as is: nodes %+.1f%% misses %+.1f%% | equal nodes %+.1f%%'%(nm,t,100*(n/n0-1),100*(q/q0-1),100*(q2/q0-1)))
