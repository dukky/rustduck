import re,glob,collections,math,sys
def pairs(arm):
    R={}
    for f in glob.glob(f'g/{arm}-*.pgn'):
        r=collections.defaultdict(list)
        for g in open(f).read().split('[Event ')[1:]:
            h=dict(re.findall(r'\[(\w+) "(.*?)"\]',g)); s={'1-0':1,'0-1':0,'1/2-1/2':.5}.get(h.get('Result'))
            if s is not None: r[h.get('FEN','')].append(s if h['White']=='cand' else 1-s)
        for k,v in r.items():
            if len(v)==2: R[(f.split('-')[-1],k)]=sum(v)/2
    return R
e=lambda x:-400*math.log10(1/min(max(x,.001),.999)-1)
def ci(v):
    n=len(v); m=sum(v)/n; s=(sum((x-m)**2 for x in v)/n/n)**.5; return m,s
P={}
for a in sys.argv[1:]:
    P[a]=pairs(a); v=list(P[a].values())
    if len(v)<5: continue
    m,s=ci(v); print(f'{a:6s} {2*len(v):5d} games {e(m):+.1f} [{e(m-1.96*s):+.1f}, {e(m+1.96*s):+.1f}]')
if len(sys.argv)>2:
    A,B=P[sys.argv[1]],P[sys.argv[2]]; k=[x for x in A if x in B]
    if len(k)>5:
        ma=sum(A[x] for x in k)/len(k); d,s=ci([A[x]-B[x] for x in k]); sl=400/math.log(10)*4*.5
        g=400/math.log(10)/(max(.05,(ma-d/2)*(1-ma+d/2)))
        print(f'{sys.argv[1]}-{sys.argv[2]} {len(k)} openings {g*d:+.1f} [{g*(d-1.96*s):+.1f}, {g*(d+1.96*s):+.1f}] Elo')
