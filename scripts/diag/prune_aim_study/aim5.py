import sys
sys.argv=sys.argv[:2]
from aim2 import *
D=load(sys.argv[1]);w=D['w'];base=D['dec']>0;d=D['d']
L=[6,9,13]
def rule(r,A,B,S,M):
    left=np.maximum(d-r,0);lim=np.interp(left,[1,2,3],L)+M
    return ((d<=3)&(D['idx']>=np.maximum(lim,1)))|((D['ev']+B+A*left<=0)&(D['chk']==0)&(d<=8))|((D['loss']<-S*left*left)&(d<=8))
def cmpr(n,P):
    # control: today's order of moves, each depth pruned exactly as much as P does
    tot={};Q=np.zeros(len(w),bool)
    for k in range(1,9):
        s=np.where(d==k)[0];W=w[s];dec=D['dec'][s];e=1e-6*rng.random(len(s));want=W[P[s]].sum()/W.sum()
        sc={2:np.where(D['chk'][s]==1,-1e9,-D['ev'][s])+e,4:np.where(D['loss'][s]>=0,-1e9,-D['loss'][s])+e}
        if k<=3:sc[1]=D['idx'][s]+e
        sh={b:W[(dec&b)>0].sum()/W.sum() for b in sc};lo,hi=0,4.
        for _ in range(20):
            f=(lo+hi)/2;u=np.zeros(len(s),bool)
            for b in sc:
                if sh[b]>0:u|=sc[b]>=qthr(sc[b],W,min(1,sh[b]*f))
            if W[u].sum()/W.sum()<want:lo=f
            else:hi=f
        Q[s]=u
    print(n)
    for nm,lo,hi in(('d1',1,1),('d2',2,2),('d3',3,3),('d4-8',4,8),('d1-8',1,8)):
        q=(d>=lo)&(d<=hi);x=boot(D,Q,P,q);y=boot(D,Q,P,q,'nP')
        print('  %-5s share today %.1f new %.1f control %.1f | misses new/control %.2f [%.2f,%.2f] (%d,%d) today %d | nodes %.2f'%(nm,*(100*w[q&X].sum()/w[q].sum() for X in(base,P,Q)),*x,(D['beatF'][q]&base[q]).sum(),y[0]))
g=gated(D)
cmpr('gated, all signals',rule(g,55,-20,50,0))
cmpr('raw, all signals',rule(red(D),55,-20,80,0))
cmpr('raw, no cut node',rule(red(D,minus='c'),37.5,-20,80,0))
