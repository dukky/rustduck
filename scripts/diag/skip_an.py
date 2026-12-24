import glob,re,sys,collections
import numpy as np
P=sys.argv[1]; fs=sorted(glob.glob(f'skipd/{P}.*.[wb]')); G=sorted({int(f.split('.')[-2]) for f in fs})
T=np.zeros(2); R=np.zeros((40,5)); RG=collections.defaultdict(lambda:np.zeros((40,5))); TG=collections.defaultdict(lambda:np.zeros(2)); C=collections.defaultdict(lambda:np.zeros((len(G),7)))
for f in fs:
    g=int(f.split('.')[-2]); gi=G.index(g)
    for l in open(f):
        t=l.split()
        if t[0]=='T': x=np.array(t[1:],float); T+=x; TG[g]+=x
        elif t[0]=='R': x=np.array(t[2:],float); R[int(t[1])]+=x; RG[g][int(t[1])]+=x
        else: C[tuple(map(int,t[1:7]))][gi]+=np.array(t[7:],float)
print(P,'games',len(G),'nodes %.0fM evals/node %.2f'%(T[0]/1e6,T[1]/T[0]))
names=[f'low, <= {s} short, by {m}' for s in (1,2,4,'any') for m in (0,50,100)]+[f'low incl deep enough, by {m}' for m in (0,50,100)]+['low any short, move 4+','low any short, entry depth>=1','every eligible quiet']
n=18
for a in open('skipd/args').read().split():
    if a[0]=='e': v=a[2:].split(','); names.append('eval below by %s+%d/ply'%(v[0],int(v[1])-int(v[0])))
    else: names.append('random %.1f%%'%(int(a[2:])/1e4))
print('%-34s %7s %7s %7s %7s | lost per 1M nodes saved | lost %% of skipped'%('outermost skipped','moves/k','nodes%','beyond%','evals%'))
for i,nm in enumerate(names):
    r=R[i]; print('%-34s %7.1f %7.2f %7.2f %7.2f | %8.0f | %.3f'%(nm,1000*r[0]/T[0],100*r[1]/T[0],100*(r[1]-r[0])/T[0],100*r[2]/T[1],1e6*r[3]/max(r[1]-r[0],1),100*r[3]/max(r[0],1)))
if len(sys.argv)>2:
    st=['none','above','low, wrong bound','low, deep enough']+[f'low, {k} short' for k in range(1,9)]
    tot=sum(v.sum(0) for v in C.values())
    print('\nby state: share of moves, nodes (nested), beyond visit, evals; beat alpha as played %, at full depth %')
    for s in range(12):
        x=sum((v.sum(0) for k,v in C.items() if k[1]==s),np.zeros(7)); 
        if x[0]: print('%-20s %.3f %.3f %.3f %.3f | %.3f %.3f | nodes per move %.1f one-node %.2f'%(st[s],*(x[:3]/tot[:3])[:2],(x[1]-x[0])/(tot[1]-tot[0]),x[2]/tot[2],100*x[3]/x[0],100*x[6]/max(x[5],1),x[1]/x[0],x[4]/x[0]))
    print('by child depth'); 
    for d in range(16):
        x=sum((v.sum(0) for k,v in C.items() if k[0]==d),np.zeros(7)); y=sum((v.sum(0) for k,v in C.items() if k[0]==d and k[1]>=4),np.zeros(7))
        if x[0]: print('%2d moves %.3f nodes %.3f | low&short: share of moves %.2f nodes/move %.1f beat %.3f full %.3f; others beat %.3f full %.3f'%(d,x[0]/tot[0],x[1]/tot[1],y[0]/x[0],y[1]/max(y[0],1),100*y[3]/max(y[0],1),100*y[6]/max(y[5],1),100*(x[3]-y[3])/max(x[0]-y[0],1),100*(x[6]-y[6])/max(x[5]-y[5],1)))
    # best rule of each family: cells sorted by loss per node on half the games, judged on the other half
    A=np.arange(len(G))%2==0
    fam={'random':lambda k:0,'eval margin':lambda k:(k[0],k[3]),'entry (state, margin)':lambda k:(k[0],k[1],k[2]),'both':lambda k:(k[0],k[1],k[2],k[3])}
    print('\nfitted on half of the games, judged on the other: % of all fail highs (as played | at full depth) lost at a share of nested nodes beyond visits')
    Q=[.03,.05,.1,.2,.3]
    for loss,li in (('as played',3),('full depth',6)):
      for nm,fn in fam.items():
        out=np.zeros(len(Q)); 
        for tr in (A,~A):
            D=collections.defaultdict(lambda:np.zeros((2,2)))
            for k,v in C.items():
                key=fn(k); 
                if k[1]==3: continue
                a,b=v[tr].sum(0),v[~tr].sum(0)
                sc=(lambda x:x[3]) if li==3 else (lambda x:x[6]/max(x[5],1e-9)*x[0] if x[5]>0 else x[3])
                D[key]+=[[a[1]-a[0],sc(a)],[b[1]-b[0],sc(b)]]
            Z=np.array(list(D.values())); p=Z[:,0,1].sum()/Z[:,0,0].sum(); s=(Z[:,0,1]+p*2000)/(Z[:,0,0]+2000); o=np.argsort(s); n_=np.cumsum(Z[o,1,0])/Z[:,1,0].sum(); l_=np.cumsum(Z[o,1,1])/Z[:,1,1].sum()
            out+=np.interp(Q,np.r_[0,n_],np.r_[0,l_])/2
        print('  %-10s %-24s'%(loss,nm),' '.join('%4.0f%%: %5.2f'%(100*q,100*x) for q,x in zip(Q,out)))
