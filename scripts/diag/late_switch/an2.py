"""Stage 2 analysis, written before the data (STAGE2.md)."""
import json,glob,sys,random,collections
NM="LMR_LESS LMR_MORE VERIFY IIR RFP RAZOR NMP PROBCUT QPRUNE CAPSEE TTCUT MULTICUT SE_EXT SE_NEG ORDER".split()
CK=(200000,300000,500000)
D=[json.loads(l) for f in glob.glob(sys.argv[1]) for l in open(f)]
C=collections.defaultdict(list)
for r in D: C[r['k'].split('o')[1]].append(r)
rng=random.Random(3); keys=sorted(C)
print('roots',len(D),'openings',len(C))
def dq(r,m,j):
    b=r['ms'][j]
    return 0 if m==b or m is None else max(-200,min(200,r['vals'][m]-r['vals'][b]))
grp=lambda d:0 if d<=8 else 1 if d<=10 else 2
rec=[] # opening, class (-1 control), window, group, signed, churn, gain, regr
for r in D:
    for t,v in r['R'].items():
        if t[:2] not in('ev','ct') or not v[2]: continue
        n,_,d,_=v[2].split(','); n=int(n)
        c,w=(int(t[2:].split('.')[0]),int(t.split('.')[1])) if t[:2]=='ev' else (-1,int(t[2]))
        js=[j for j in range(3) if CK[j]>n]
        q=[dq(r,v[0][j],j) for j in js]; ch=[v[0][j]!=r['ms'][j] for j in js]
        rec.append((r['k'].split('o')[1],c,w,grp(int(d)),sum(q)/len(q),sum(ch)/len(ch),sum(x>=15 for x in q)/len(q),sum(x<=-15 for x in q)/len(q)))
agg=collections.defaultdict(lambda:[0,0,0,0,0])
for o,c,w,g,*x in rec:
    a=agg[o,c,w,g]; a[0]+=1
    for i in range(4): a[i+1]+=x[i]
def tot(ks,c,w,g):
    s=[0]*5
    for k in ks:
        a=agg.get((k,c,w,g))
        if a: s=[x+y for x,y in zip(s,a)]
    return s
def diff(ks,c,w):
    """class mean, control mean weighted to the class's depth groups"""
    T=[tot(ks,c,w,g) for g in range(3)]; K=[tot(ks,-1,w,g) for g in range(3)]
    use=[g for g in range(3) if T[g][0] and K[g][0]]; n=sum(T[g][0] for g in use)
    if not n: return None
    a=[sum(T[g][i] for g in use)/n for i in range(1,5)]
    b=[sum(T[g][0]*K[g][i]/K[g][0] for g in use)/n for i in range(1,5)]
    return n,a,b
B=4000; samp=[[rng.choice(keys) for _ in keys] for _ in range(B)]
print('class      win    n   signed  ctrl  | diff (95%) [99.85%] | churn ctrl | gain regr %, ctrl gain regr %')
for w in range(3):
    for c in (0,1,2,3,6,7,8,10,11,12,13):
        x=diff(keys,c,w)
        if not x: continue
        n,a,b=x
        v=sorted(y[1][0]-y[2][0] for y in (diff(s,c,w) for s in samp) if y); m=len(v)
        lo=v[int(.00075*m)]; ok='PASS' if lo>0 and a[2]>a[3] else ''
        print(f'{NM[c]:9s} {w} {n:5d} {a[0]:+.3f} {b[0]:+.3f} | {a[0]-b[0]:+.3f} ({v[int(.025*m)]:+.3f},{v[int(.975*m)]:+.3f}) [{lo:+.3f},{v[int(.99925*m)]:+.3f}] | {100*a[1]:.1f} {100*b[1]:.1f} | {100*a[2]:.2f} {100*a[3]:.2f}, {100*b[2]:.2f} {100*b[3]:.2f} {ok}')
S=['noise1','noise2','noise3','edge1','edge2','edge3']
def cb(f,q=.95):
    a={k:(sum(f(r) for r in C[k]),len(C[k])) for k in keys}
    m=sum(x for x,_ in a.values())/len(D); v=sorted(sum(a[k][0] for k in s)/sum(a[k][1] for k in s) for s in samp)
    return f'{m:+.2f} [{v[int((1-q)/2*B)]:+.2f},{v[int((1+q)/2*B)]:+.2f}]'
val=lambda r,m:max(-1000,min(1000,r['vals'][m])) if r['vals'] else 0
def cl(x): return max(-200,min(200,x))
pc=lambda r,j:sum(dq(r,r['R'][p][0][j],j) for p in('pc7','pc8'))/2-sum(dq(r,r['R'][p][0][j],j) for p in S)/6
print('ProbCut policy, signed vs neutral:',cb(lambda r:sum(pc(r,j) for j in range(3))/3),' by checkpoint',*[cb(lambda r,j=j:pc(r,j)) for j in range(3)])
for p in S: print(' ',p,'vs other neutral',cb(lambda r:sum(dq(r,r['R'][p][0][j],j)-sum(dq(r,r['R'][u][0][j],j) for u in S if u!=p)/5 for j in range(3))/3))
print('neutral runs vs unchanged search:',cb(lambda r:sum(dq(r,r['R'][p][0][j],j) for p in S for j in range(3))/18),'churn %',cb(lambda r:100*sum(r['R'][p][0][j]!=r['ms'][j] for p in S for j in range(3))/18))
for a,b in((0,1),(1,2),(0,2)): print(f'yardstick {CK[a]}->{CK[b]} signed gain (6 neutral runs):',cb(lambda r:sum(cl(val(r,r['R'][p][0][b])-val(r,r['R'][p][0][a])) for p in S)/6))
