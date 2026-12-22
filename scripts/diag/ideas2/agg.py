import json,sys,random
R=[r for f in sys.argv[1:] for r in json.load(open(f))]
A=[r for r in R if r['i']%2]; B=[r for r in R if r['i']%2==0]
def s(S,k,key='rule'):
    n=sum(r['nodes'] for r in S); u=sum(r[key][k][0] for r in S); c=sum(r[key][k][1] for r in S); w=sum(r[key][k][2] for r in S)
    return 100*u/n,c/max(1,len(S)),100*w/max(1,c)
print(len(A),len(B),'positions')
for lo in '10':
    print('FAIL', 'HIGH' if lo=='1' else 'LOW','  best on dev with err<=2, then judged')
    g=sorted(((s(A,k),k) for k in A[0]['rule'] if k[0]==lo),reverse=True)
    for v,k in [x for x in g if x[0][2]<=2][:4]: print(k,'dev %.2f%% n%.0f err %.2f'%v,'judge %.2f%% n%.0f err %.2f'%s(B,k))
    print(' largest any error:',[(k,'%.1f%% err %.1f'%(v[0],v[2])) for v,k in g[:3]])
    for k in (1,2,3,4): print('  k<=',k,' '.join('m%d:%.2f/%.1f'%(m,*(lambda v:(v[0],v[2]))(s(B,f'{lo},{k},{m},4'))) for m in (0,25,50,100,150,200,300)))
    # class margins: per class pick smallest-margin setting with dev err<=2 (largest share; not unioned across nesting), compare with single margin same metric
    one=max((sum(s(A,f'{lo},{k},{m},{c}','cls')[0] for c in range(8)),k,m) for k in (1,2,3,4) for m in (0,25,50,75,100,150,200,300,400) if sum(r['cls'][f'{lo},{k},{m},{c}'][2] for r in A for c in range(8))<=.02*max(1,sum(r['cls'][f'{lo},{k},{m},{c}'][1] for r in A for c in range(8)))) if any(1 for _ in [0]) else None
    print(' single (sum of subtrees) dev',one,'judge %.2f'%sum(s(B,f'{lo},{one[1]},{one[2]},{c}','cls')[0] for c in range(8)))
    tot=0;W=C=0;ch=[]
    for c in range(8):
        best=max([(s(A,f'{lo},{k},{m},{c}','cls')[0],k,m) for k in (1,2,3,4) for m in (0,25,50,75,100,150,200,300,400) if s(A,f'{lo},{k},{m},{c}','cls')[2]<=2],default=None)
        if best:
            key=f'{lo},{best[1]},{best[2]},{c}'; tot+=s(B,key,'cls')[0]; C+=sum(r['cls'][key][1] for r in B); W+=sum(r['cls'][key][2] for r in B); ch.append((c,best[1],best[2]))
    print(' class margins judge %.2f err %.2f'%(tot,100*W/max(1,C)),ch)
print('ETC')
for d in map(str,range(2,13)):
    v=s(R,d,'etc'); n=sum(r['nodes'] for r in R); pr=sum(b for r in R for k,(a,b) in r['P'].items() if int(k)>=int(d))
    x=[100*r['etc'][d][0]/r['nodes'] for r in R]; bs=sorted(sum(random.choices(x,k=len(x)))/len(x) for _ in range(500))
    print('d>=',d,'saved %.2f%% [%.2f %.2f] hits/pos %.0f disagree %.1f%% probes/node %.1f%%'%(v[0],bs[12],bs[487],v[1],v[2],100*pr/n))
