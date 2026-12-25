from aim2 import *
def joint(D,r,mult,depths=range(4,9),a=37.5):
    """share of quiets pruned = today's at that depth x mult, each rule scaled alike"""
    out=np.zeros(len(r),bool);w=D['w'];rg=np.random.default_rng(3)
    for d in depths:
        s=np.where(D['d']==d)[0];W=w[s];dec=D['dec'][s];e=1e-6*rg.random(len(s))
        fu=np.where(D['chk'][s]==1,-1e9,-D['ev'][s]+a*r[s])+e
        ex=np.where(D['loss'][s]>=0,-1e9,np.sqrt(np.maximum(-D['loss'][s],0)/17)+r[s])+e
        fs=W[(dec&2)>0].sum()/W.sum();es=W[(dec&4)>0].sum()/W.sum();tot=min(1,mult*W[dec>0].sum()/W.sum())
        lo,hi=0,4.
        for _ in range(20):
            f=(lo+hi)/2;u=(fu>=qthr(fu,W,min(1,fs*f))) if fs>0 else np.zeros(len(s),bool)
            u=u|(ex>=qthr(ex,W,min(1,es*f)))
            if W[u].sum()/W.sum()<tot:lo=f
            else:hi=f
        out[s]=u
    return out
parts=[load(p) for p in sys.argv[1:]]
for i,p in enumerate(parts):
    k=p['d']>=4
    for c in p:p[c]=p[c][k]
    p['w']=p['w']/p['w'].sum()
D={c:np.concatenate([p[c] for p in parts]) for c in parts[0]}
w=D['w'];print('rows',len(w),[len(p['w']) for p in parts],[len(set(p['g'])) for p in parts])
V={'today order':0*w,'gated, all signals':gated(D),'gated, no cut':gated(D,'c'),'history+check':red(D,sig='hk')*((D['d']>=3)&(D['idx']>=3)),'cut only':red(D,sig='c')}
for m in(1,1.25,1.5,2):
    A=joint(D,V['today order'],m);print('pruned x%.2f'%m)
    for n,r in V.items():
        P=joint(D,r,m);s=D['d']<=8;x=boot(D,A,P,s);y=boot(D,A,P,s,'nP')
        print('  %-20s misses %.2f [%.2f,%.2f] (%d,%d)  nodes saved %.2f [%.2f,%.2f]  misses/100k pruned %.1f'%(n,*x,*y[:3],1e5*(w*D['beatF']*P)[s].sum()/(w*P)[s].sum()))
print('depth 9+: misses per 100k decisions, % of the nodes of these quiets saved, (events)')
s=np.where(D['d']>=9)[0]
for n,r in V.items():
    o=[]
    for sh in(.2,.3,.4,.5,.6):
        sc=np.where(D['chk'][s]==1,-1e9,-D['ev'][s]+37.5*(r[s]-D['d'][s]));t=qthr(sc,w[s],sh);P=sc>=t
        o.append('%d%%: %.1f %.0f%% (%d)'%(100*sh,1e5*(w*D['beatF'])[s][P].sum()/w[s].sum(),100*(w*D['nP'])[s][P].sum()/(w*D['nP'])[s].sum(),D['beatF'][s][P].sum()))
    print('  %-20s'%n,' | '.join(o))
