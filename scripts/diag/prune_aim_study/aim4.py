from aim2 import *
D=load(sys.argv[1]);w=D['w'];base=D['dec']>0;print('rows',len(w),'games',len(set(D['g'])))
s=(D['d']>=1)&(D['d']<=8);t=(D['d']>=3)&(D['d']<=8)
def show(n,P):
    o=[]
    for q in(t,s):
        x=boot(D,base,P,q);y=boot(D,base,P,q,'nP')
        o.append('%.2f [%.2f,%.2f] (%d,%d) nodes %.3f share %.1f/%.1f'%(*x,y[0],100*w[q&P].sum()/w[q].sum(),100*w[q&base].sum()/w[q].sum()))
    print('%-34s'%n,'d3-8',o[0],'| d1-8',o[1])
g=gated(D)
for a,l in((37.5,3.5),(15,1.5),(20,3.5),(75,3.5),(37.5,7)):show('gated, all, %g cp %g moves a ply'%(a,l),policy(D,g,a,l))
for a,l in((37.5,3.5),(15,1.5),(20,3.5),(75,7)):show('raw, all, %g cp %g moves a ply'%(a,l),policy(D,red(D),a,l))
# one formula for all depths, three constants fitted to today's share by depth
d=D['d'];L=[6,9,13]
def rule(r,A,B,S,M):
    left=np.maximum(d-r,0)
    lim=np.interp(left,[1,2,3],L)+M
    return ((d<=3)&(D['idx']>=np.maximum(lim,1)))|((D['ev']+B+A*left<=0)&(D['chk']==0)&(d<=8))|((D['loss']<-S*left*left)&(d<=8))
W=[w[d==k].sum() for k in range(1,9)];T0=[w[(d==k)&base].sum()/W[k-1] for k in range(1,9)]
for n,r in(('one formula, gated',g),('one formula, raw',red(D)),('one formula, raw no cut',red(D,minus='c'))):
    best=None
    for A in(30,37.5,45,55,65,80):
        for B in(-20,0,20,40):
            for S in(17,25,35,50,80):
                for M in(0,1,2,4,6):
                    P=rule(r,A,B,S,M);e=sum(W[k-1]*(w[(d==k)&P].sum()/W[k-1]-T0[k-1])**2 for k in range(1,9))
                    if best is None or e<best[0]:best=(e,A,B,S,M)
    show(n+' %s'%(best[1:],),rule(r,*best[1:]))
