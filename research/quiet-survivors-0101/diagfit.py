# diagfit.py : does "stands after the captures" find what today's search misses, better than other signs at the same number of rescues? stdlib only
import random,collections
# kind root node depth top raw q qnodes t0 t2 move idx hist reduction verdict cut ('P' lines: root node depth alpha fen)
N=collections.defaultdict(list); game={}
for w in range(4):
    G=open(f'roots.{w}').read().split()
    for l in open(f'sd.{w}'):
        t=l.split()
        if t[0]=='P' or len(t)!=16 or int(t[1])>len(G): continue
        del t[10]
        k=(w,int(t[1]),int(t[2])); N[k].append((t[0],*map(int,t[3:]))); game[k]=G[int(t[1])-1]
rnd=random.Random(1)
def study(name,pick,miss):
    S=[(game[k],[m for m in v if pick(m)]) for k,v in N.items()]; S=[x for x in S if x[1]]
    M=sum(len(v) for _,v in S); b=sum(miss(m) for _,v in S for m in v)
    print(f'\n== {name}: {len(S)} nodes, {M} moves, missed today {b} ({100*b/max(M,1):.2f}%); nodes holding one {100*sum(any(map(miss,v)) for _,v in S)/max(len(S),1):.1f}%')
    def first(sign): return [(g,miss(m),m) for g,v in S for m in [next((m for m in v if sign(m)),None)] if m]
    q=first(lambda m:m[2]>0 and m[4]>0); n=len(q)
    if n<30: print('too few',n); return
    def level(f): # threshold giving as many rescues as the captures sign
        X=sorted((max(f(m) for m in v) for _,v in S),reverse=True); return X[min(n,len(X))-1]
    A={'captures, null window':q}
    for nm,f in (('value of the child',lambda m:m[2]),('raw value',lambda m:m[3]),('history',lambda m:m[9])):
        c=level(f); A[nm]=first(lambda m:f(m)>=c)
    # best captures score of the node instead of the first that clears
    A['captures, best of node']=[(g,miss(m),m) for g,v in S for m in [max(v,key=lambda m:m[4])] if m[4]>0]
    p=n/len(S); A['chance']=[(g,miss(m),m) for g,v in S for m in [rnd.choice(v)] for _ in range(1) if rnd.random()<p]
    P={nm:sum(x[1] for x in a)/max(len(a),1) for nm,a in A.items()}
    gs=sorted({g for g,_ in S}); agg={nm:collections.Counter() for nm in A}
    for nm,a in A.items():
        for g,y,_ in a: agg[nm][g,0]+=1; agg[nm][g,1]+=y
    for nm,a in A.items():
        B=[];D=[]
        for i in range(300):
            s=rnd.choices(gs,k=len(gs)); r=lambda z:sum(agg[z][g,1] for g in s)/max(1,sum(agg[z][g,0] for g in s)); B.append(r(nm)); D.append(r('captures, null window')/max(1e-9,r(nm)))
        B.sort();D.sort(); print(f'  {nm:24s} rescues {len(a):6d} right {100*P[nm]:5.1f}% [{100*B[7]:.1f}, {100*B[292]:.1f}]  captures sign is {P["captures, null window"]/max(P[nm],1e-9):.2f} times as good [{D[7]:.2f}, {D[292]:.2f}]  finds {100*sum(x[1] for x in a)/max(b,1):.0f}% of the missed')
    al=[m for _,v in S for m in v]
    for nm,c in (('value under alpha',lambda m:m[2]<=0),('over, captures refute',lambda m:m[2]>0 and m[4]<=0),('over, survives',lambda m:m[2]>0 and m[4]>0)):
        z=[m for m in al if c(m)]; print(f'  {nm:24s} {len(z):7d} moves ({100*len(z)/M:.1f}%)  missed {100*sum(map(miss,z))/max(1,len(z)):.2f}%  beat alpha {100*sum(m[6] for m in z)/max(1,len(z)):.2f}%  2 plies deeper {100*sum(m[7] for m in z)/max(1,len(z)):.2f}%  probe nodes {sum(m[5] for m in z)/max(1,len(z)):.1f}')
study('reduced quiets, depth 5+',lambda m:m[0]=='R' and m[1]>=5,lambda m:m[6]==1 and m[11]==0)
study('reduced quiets, depth 5+, truth 2 plies deeper',lambda m:m[0]=='R' and m[1]>=5,lambda m:m[7]==1 and m[11]==0)
study('reduced quiets, depth 3-4',lambda m:m[0]=='R' and m[1]<5,lambda m:m[6]==1 and m[11]==0)
study('pruned by count, depth 1 (the truth is the sign itself)',lambda m:m[0]=='L' and m[1]==1,lambda m:m[6]==1)
study('pruned by count, depth 2-3',lambda m:m[0]=='L' and m[1]>1,lambda m:m[6]==1)
study('pruned by futility, depth 2+',lambda m:m[0]=='F' and m[1]>1,lambda m:m[6]==1)
study('pruned, either, depth 1, truth 2 plies deeper',lambda m:m[0] in 'LF' and m[1]==1,lambda m:m[7]==1)
study('pruned, either, depth 2+, truth 2 plies deeper',lambda m:m[0] in 'LF' and m[1]>1,lambda m:m[7]==1)
