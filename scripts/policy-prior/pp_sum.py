import sys,glob,re,math,random
random.seed(1)
tag=sys.argv[1]; P=[]
for f in sorted(glob.glob(f'/home/USER/agents/policy-prior/out/{tag}-*-[01]')):
    cur=None
    for l in open(f):
        if not l.startswith('ARM'): continue
        if 'agree=' not in l: l=l.rstrip()+' agree=[0,0,0,0,0,0,0,0]'
        a=l.split()[1]
        if cur is None or a in cur: cur={};P.append(cur)
        d=dict(x.split('=',1) for x in re.sub(r', ',',',l).split()[2:])
        cur[a]=(int(d['nodes']),d['bm'],int(d['score']),{k:[int(x) for x in d[k].strip('[]').split(',')] for k in ('pv','pvf','nott','nottf','root','rootf','asked','found','differs','agree')})
arms=list(P[0]); P=[p for p in P if len(p)==len(arms)]; b=arms[0]; n=len(P)
print('positions',n,'mean base nodes',sum(p[b][0] for p in P)//n)
idx=[[random.randrange(n) for _ in range(n)] for _ in range(1000)]
pct=lambda f,k:100*f/max(k,1)
for a in arms:
    L=[math.log(p[a][0]/p[b][0]) for p in P]; m=sum(L)/n; se=(sum((x-m)**2 for x in L)/(n-1)/n)**.5
    S=[(p[a][0],p[b][0]) for p in P]
    bs=sorted(sum(S[i][0] for i in I)/sum(S[i][1] for i in I) for I in idx)
    T=lambda k,i:sum(p[a][3][k][i] for p in P)
    sv=lambda x:100*(1-math.exp(x))
    pf=' '.join('%.1f'%pct(T('pvf',i),T('pv',i)) for i in range(3)); nf=' '.join('%.1f'%pct(T('nottf',i),T('nott',i)) for i in range(3))
    allpv=pct(sum(T('pvf',i) for i in range(3)),sum(T('pv',i) for i in range(3)))
    print(f"{a:12s} geo saved {sv(m):5.1f}% [{sv(m+1.96*se):5.1f},{sv(m-1.96*se):5.1f}] sum saved {100*(1-sum(x for x,_ in S)/sum(y for _,y in S)):5.1f}% [{100*(1-bs[974]):5.1f},{100*(1-bs[25]):5.1f}] first=best pv {allpv:.1f} ({pf}) noTT ({nf}) n/pos {sum(T('nott',i) for i in range(3))/n:.0f}/{sum(T('pv',i) for i in range(3))/n:.0f} root {pct(T('rootf',0),T('root',0)):.1f} found {pct(T('found',0),T('asked',0)):.0f} same-bm {100*sum(p[a][1]==p[b][1] for p in P)/n:.0f}")
    A=[T('agree',i) for i in range(8)]
    if A[0]: print('             prior vs first, TT nodes: n %d first %.1f prior %.1f rescues %.1f | no-TT nodes: n %d first %.1f prior %.1f rescues %.1f'%(A[0],*[pct(x,A[0]) for x in A[1:4]],A[4],*[pct(x,A[4]) for x in A[5:]]))
