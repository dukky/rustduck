from aim import *
def gated(D,minus=''):
    """the reduction the engine would apply (minus the child-eval term): none below depth 3 or move 3, 0..depth-2 plies, not rounded"""
    r=red(D,minus=minus);r[(D['d']<3)|(D['idx']<3)]=0
    return np.clip(r,0,np.maximum(D['d']-2,0))
def boot(D,A,B,s,col='beatF',n=400):
    """misses of B over misses of A on rows s, block bootstrap (blocks of rows in file order)"""
    blk=(np.arange(len(D['w']))//400)[s];w=(D['w']*D[col])[s]
    k=blk.max()+1;a=np.bincount(blk,w*A[s],k);b=np.bincount(blk,w*B[s],k);R=np.random.default_rng(2)
    v=[]
    for _ in range(n):
        i=R.integers(0,k,k);v.append(b[i].sum()/max(a[i].sum(),1e-9))
    return b.sum()/max(a.sum(),1e-9),*np.percentile(v,[2.5,97.5]),int((D[col][s]&A[s]).sum()),int((D[col][s]&B[s]).sum())
if __name__=='__main__':
    D=load(sys.argv[1]);w=D['w'];print('rows',len(w),'games',len(set(D['g'])))
    base=D['dec']>0
    print('misses at equal pruning against today: ratio [95%] (raw events today, new); nodes in pruned moves, ratio')
    V={'gated, all signals':gated(D),'gated, no cut':gated(D,'c'),'raw, all signals':red(D),'raw, no cut':red(D,minus='c'),'raw, history+check':red(D,sig='hk')}
    for n,r in V.items():
        P=policy(D,r);o=[]
        for lo,hi in((1,2),(3,3),(4,8),(3,8),(1,8)):
            s=(D['d']>=lo)&(D['d']<=hi);x=boot(D,base,P,s)
            o.append('d%d-%d %.2f [%.2f,%.2f] (%d,%d) n%.3f'%(lo,hi,*x,(w*D['nP']*P)[s].sum()/(w*D['nP']*base)[s].sum()))
        print('%-20s'%n,' | '.join(o))
    print('depth 9+, quiets that give no check: misses per 100k decisions when the lowest x% by score go, nodes saved % of all nodes there')
    s=np.where(D['d']>=9)[0]
    for n,r in {'eval only':0*w,**V}.items():
        o=[]
        for sh in(.1,.2,.3,.5):
            sc=np.where(D['chk'][s]==1,-1e9,-D['ev'][s]+37.5*(r[s]-D['d'][s]));t=qthr(sc,w[s],sh);P=sc>=t
            o.append('%d%%: %.1f, %.0f%%, (%d)'%(100*sh,1e5*(w*D['beatF'])[s][P].sum()/w[s].sum(),100*(w*D['nP'])[s][P].sum()/(w*D['nP'])[s].sum(),D['beatF'][s][P].sum()))
        print('%-20s'%n,' | '.join(o))
    print('share of all nodes in searched quiets by depth (sampled, nested counted again):')
    print(' '.join('d%d %.1f%%'%(d,100*(w*D['nP']*~base)[D['d']==d].sum()/(w*D['nP']*~base).sum()) for d in range(1,16)))
