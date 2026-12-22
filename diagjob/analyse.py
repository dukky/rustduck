import json,glob,math,sys
P=[json.loads(l) for f in glob.glob(sys.argv[1]) for l in open(f)]
print('positions',len(P))
def ex(p,a):
    m=p['r'][a][0]; w=p['j'].get(m); return (w[1][0]+w[1][1]/2)/1000 if w else 0.0
def st(x):
    n=len(x); m=sum(x)/n; return m,1.96*math.sqrt(sum((a-m)**2 for a in x))/n,n
def cmp(a,b):
    Q=[p for p in P if a in p['r'] and b in p['r']]
    d=[ex(p,a)-ex(p,b) if p['r'][a][0]!=p['r'][b][0] else 0. for p in Q]
    return st(d)+(sum(p['r'][a][0]!=p['r'][b][0] for p in Q)/len(Q),)
s=lambda a,b:print('%-16s - %-16s dE %+.5f +-%.5f n %d differ %.3f'%((a,b)+cmp(a,b)))
print('gain per node step (calibration: ~76 Elo per doubling in games)')
for e in ('base','clover','basewarm','cloverwarm'): s(e+'@500',e+'@100')
for e in ('base','clover'): s(e+'@2000',e+'@500')
print('base vs clover');[s('base@%d'%n,'clover@%d'%n) for n in (100,500,2000)]; [s('basewarm@%d'%n,'cloverwarm@%d'%n) for n in (100,500)]
print('warm effect'); [s(e+'warm@%d'%n,e+'@%d'%n) for n in (100,500) for e in ('base','clover')]
def did(a,b,c,d,t):
    Q=[p for p in P if all(x in p['r'] for x in (a,b,c,d))]
    print(t,'%+.5f +-%.5f n %d'%st([ex(p,a)-ex(p,b)-ex(p,c)+ex(p,d) for p in Q]))
did('clover@500','clover@100','base@500','base@100','clover gain - our gain 100->500 fresh')
did('cloverwarm@500','cloverwarm@100','basewarm@500','basewarm@100','clover gain - our gain 100->500 warm')
did('clover@2000','clover@500','base@2000','base@500','clover gain - our gain 500->2000')
print('arms vs base')
for v in ('ctl','partial','allnode','deeplmr','dext','rfp10','capcentre','hist50','corr50'):
    for n in (100,500): s('%s@%d'%(v,n),'base@%d'%n)
    did(v+'@500','base@500',v+'@100','base@100','   interaction')
