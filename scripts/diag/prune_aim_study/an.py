import glob,sys,numpy as np
from math import log
C='rate d idx ev loss good hist chk cut waspv imp dec beatF nF stopF beatP nP stopP'.split()
def load(pat):
    X=[];G=[]
    for f in sorted(glob.glob(pat)):
        g=int(f.split('.')[-2])
        for l in open(f):
            v=l.split()
            if len(v)==18: X.append([int(x) for x in v]);G.append(g)
    X=np.array(X);D={c:X[:,i] for i,c in enumerate(C)};D['g']=np.array(G);D['w']=1e6/D['rate']
    k=(D['stopF']==0)
    return {a:b[k] for a,b in D.items()}
T=np.zeros((64,64))
for d in range(1,64):
    for m in range(1,64): T[d,m]=round((log(d)*log(m)/1.94-0.26)*1024)
if __name__=='__main__':
    D=load(sys.argv[1]);w=D['w'];p=D['dec']>0
    print('rows',len(w),'games',len(set(D['g'])))
    print('d  share%  pruned% (lmp fut see)  beat% pruned  beat% kept | nodesP pruned kept')
    for d in list(range(1,13))+[99]:
        s=(D['d']==d) if d<99 else D['d']>12
        if not s.any(): continue
        W=w[s].sum();q=s&p;k=s&~p
        f=lambda m,x:(w[m]*x[m]).sum()/max(w[m].sum(),1e-9)
        print(d,s.sum(),'%.1f'%(100*W/w.sum()),'%.1f'%(100*w[q].sum()/W),*['%.1f'%(100*w[s&((D['dec']&b)>0)].sum()/W) for b in(1,2,4)],'| %.3f %.3f | %.0f %.0f'%(100*f(q,D['beatF']),100*f(k,D['beatF']),f(q,D['nP']),f(k,D['nP'])))
