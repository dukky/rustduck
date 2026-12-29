# an.py DIR : gains of all pairs under several measures, with the resampling of lines; fit against Elo.
import numpy as np, sys, os, glob
d=sys.argv[1]; rng=np.random.default_rng(1)
P=lambda x,s=300.:1/(1+np.exp(-np.clip(x,-30000,30000)/s))
POS=[l.rstrip('\n').split(';')[:4] for l in open(d+'/pos.txt')]
ARMS=[l.split()[0] for l in open('arms.txt') if l[0]!='#']; PAIRS=[l.split() for l in open('elo.txt')]
def load(k):
    r={}
    for f in glob.glob(f'{d}/jud/{k}.*'):
        for l in open(f): i,m,s,w=l.split(); r[int(i),m]=(float(s),float(w))
    return r
M={}
for a in ARMS:
    M[a]={}
    for f in glob.glob(f'{d}/out/{a}.*'):
        if f.endswith('t'): continue
        for l in open(f): i,m,s=l.split(); M[a][int(i)]=(m,float(s) if s!='None' else np.nan)
for a in('fdd','018','d14','6e2'): M[a]=M['c93']   # the same moves and scores in the pilot
J={k:load(k) for k in('A','S3','P')}; J['S']=J['S3']
N=sorted(set.intersection(*[set(v) for v in M.values()]))
def judged(k,i): return len({M[a][i][0] for a in ARMS})<2 or all((i,M[a][i][0]) in J[k] for a in ARMS)
BLK={int(f.rsplit('.',1)[1]) for f in glob.glob(d+'/jud/A.*')}&{int(f.rsplit('.',1)[1]) for f in glob.glob(d+'/jud/S3.*')}   # only blocks that both judges finished
N=[i for i in N if i//250*250 in BLK]; assert all(judged('A',i) and judged('S',i) for i in N)
g=np.array([int(POS[i][0]) for i in N]); u,gi=np.unique(g,return_inverse=True); n=len(N); ply=np.array([int(POS[i][1]) for i in N]); quarter=np.array([i%4 for i in N]); gl=np.array([int(POS[i][2]) for i in N])
B=1000; W=rng.multinomial(len(u),np.ones(len(u))/len(u),B).astype(float)   # weights of lines
cnt=np.bincount(gi,minlength=len(u)).astype(float)
def raw(k,idx=0): return {a:np.array([J[k].get((i,M[a][i][0]),(np.nan,)*2)[idx] for i in N]) for a in ARMS}
RA,RS,RW=raw('A'),raw('S'),raw('S',1)
root=np.array([np.nanmax([RA[a][j] for a in ARMS]) if not np.isnan(RA[ARMS[0]][j]) else M[ARMS[0]][N[j]][1] for j in range(n)]); root=np.nan_to_num(root); p0=P(root)
# scale of S so that its values regress on A's with slope 1 (moves within +-1000)
xa=np.concatenate([RA[a] for a in ARMS]); xs=np.concatenate([RS[a] for a in ARMS]); ok=~np.isnan(xa)&~np.isnan(xs)
def slope(s): A_,S_=P(xa[ok])-.5,P(xs[ok],s)-.5; return np.sqrt((A_**2).mean()/(S_**2).mean())
lo,hi=30.,1000.
for _ in range(40): mid=(lo*hi)**.5; lo,hi=(lo,mid) if slope(mid)>1 else (mid,hi)
SS=(lo*hi)**.5
VA={a:P(v) for a,v in RA.items()}; VS={a:P(v,SS) for a,v in RS.items()}; VW=RW
z=lambda x:np.nan_to_num(x)
def diffs(V): return np.array([100*z(V[p[2]]-V[p[3]]) for p in PAIRS])
def diffc(V,a,b): return 100*z(V[a]-V[b])
DA,DS,DW=diffs(VA),diffs(VS),diffs(VW)
def boot(D,w=None):
    w=np.ones(n) if w is None else w; D=np.atleast_2d(D)
    s=np.array([np.bincount(gi,x*w,len(u)) for x in D]); c=np.bincount(gi,w,len(u))
    return (s.sum(1)/c.sum()), (W@s.T)/(W@c)[:,None]
elo=np.array([float(p[4]) for p in PAIRS]); se=np.array([float(p[5])/1.96 for p in PAIRS]); fam=np.array([p[1] for p in PAIRS]); half=np.array([p[7] for p in PAIRS])
SG2=(elo**2).mean()-(se**2).mean()   # spread of true Elo over the pairs
AG=np.arange(-.003,.0121,.0001); TG=np.arange(0,60.1,2.)
def fit(m,C,sel):
    """gain = a*(true Elo + own scatter t) + chance; a in hundredths per Elo, reported as b = 0.01/a, Elo per 0.01.
    True Elo given the match: shrunk by its error. Returns b, interval, t, interval, log likelihood of the Elos given the gains."""
    i=np.where(sel)[0]; k=len(i); w=SG2/(SG2+se[i]**2); Ci=C[np.ix_(i,i)]; L=np.zeros((len(AG),len(TG)))
    def lg(r,S): s,ld=np.linalg.slogdet(S); return -.5*(ld+r@np.linalg.solve(S,r))
    for x,a in enumerate(AG):
        for y,t in enumerate(TG): L[x,y]=lg(m[i]-a*w*elo[i],Ci+np.diag(a*a*(w*se[i]**2+t*t)))
    x,y=np.unravel_index(L.argmax(),L.shape); a,t=AG[x],TG[y]; ca=AG[L.max(1)>L.max()-1.92]; ct=TG[L.max(0)>L.max()-1.92]
    f=lambda a: 0.01/a if a>1e-9 else np.inf
    return f(a),(f(ca[-1]),f(ca[0])),t,(ct[0],ct[-1]),L.max()-lg(m[i],Ci+np.eye(k)*a*a*(SG2+t*t))
if __name__=='__main__':
    print('positions',n,'lines',len(u),'S scale %.0f'%SS,'mean game plies %.0f'%gl.mean(),'distinct moves %.2f'%np.mean([len({M[a][i][0] for a in ARMS}) for i in N]))
    for a in('c93-50k','c93-150k','c93-200k','c93-n1','c93-n2'):
        o=[]
        for V in(VA,VS): m,b=boot(diffc(V,a,'c93')); o.append('%+.3f [%+.3f,%+.3f]'%(m[0],*np.percentile(b,[2.5,97.5])))
        print(a,'v c93',*o,'other move %.0f%%'%(100*np.mean([M[a][i][0]!=M['c93'][i][0] for i in N])))
    m,b=boot(diffc(VA,'c93-n1','c93-n2')); print('n1 v n2 %+.3f [%+.3f,%+.3f]'%(m[0],*np.percentile(b,[2.5,97.5])))
    R={}
    for k,D in(('A',DA),('S',DS),('mean',(DA+DS)/2)): m,b=boot(D); R[k]=(m,np.cov(b.T),b)
    print('pair | Elo | gain A | gain S | moves differ | spread a position A')
    for j,p in enumerate(PAIRS): print(p[0],p[1],p[2],'v',p[3],'| %+.1f ±%.1f |'%(elo[j],1.96*se[j]),*['%+.3f ±%.3f |'%(R[k][0][j],1.96*R[k][1][j,j]**.5) for k in('A','S')],'%.0f%% %.2f'%(100*np.mean([M[p[2]][i][0]!=M[p[3]][i][0] for i in N]),DA[j].std()))
    al=np.ones(len(elo),bool); core=np.abs(elo)<=60
    for k in R:
        for nm,s in(('all',al),('within 60',core)): print(k,nm,'b %.1f %s t %.0f %s  L %.2f'%(lambda r:(r[0],'[%.1f, %.1f]'%r[1],r[2],'[%.0f, %.0f]'%r[3],r[4]))(fit(R[k][0],R[k][1],s)))
