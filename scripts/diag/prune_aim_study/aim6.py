from aim3 import *
print('EQUAL NODES SAVED: misses against today\'s order pruned until it saves the same nodes')
nod=lambda P,q:(w*D['nP']*P)[q].sum()
for n,r in list(V.items())[1:4]:
    o=[]
    for m in(1,1.25,1.5):
        q=D['d']<=8;P=joint(D,r,m);goal=nod(P,q);lo,hi=.5,2.
        for _ in range(9):
            f=(lo+hi)/2;Q=joint(D,V['today order'],f)
            if nod(Q,q)<goal:lo=f
            else:hi=f
        o.append('x%.2f %.2f [%.2f,%.2f] (%d,%d)'%(m,*boot(D,Q,P,q)))
    q=D['d']>=9;s=np.where(q)[0]
    def deep(r,sh):
        sc=np.where(D['chk'][s]==1,-1e9,-D['ev'][s]+37.5*(r[s]-D['d'][s]));P=np.zeros(len(w),bool);P[s]=sc>=qthr(sc,w[s],sh);return P
    for sh in(.4,.5,.6):
        P=deep(r,sh);goal=nod(P,q);lo,hi=.1,.8
        for _ in range(12):
            f=(lo+hi)/2;Q=deep(V['today order'],f)
            if nod(Q,q)<goal:lo=f
            else:hi=f
        o.append('d9+ %d%%~%d%% %.2f [%.2f,%.2f] (%d,%d)'%(100*sh,100*f,*boot(D,Q,P,q)))
    print('  %-20s'%n,' | '.join(o))
