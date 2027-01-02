import numpy as np, subprocess, sys, os
B='/tmp/fn/'; T=B+'tgt/release/nnue-trainer'
import os as _o; NETS=[n for n in ['bl','main','c1','c2','tiny','e32','e4'] if _o.path.exists('/tmp/fn/out/val-t80-mar.'+n)]
meta=open(B+'meta.txt').read().split('---\n'); cnt={}
for l in meta[0].splitlines():
    p=l.split(); cnt[os.path.basename(p[3])]=int(p[1])
order=meta[1].split(); counts=[cnt[x] for x in order]; open(B+'counts','w').write(' '.join(map(str,counts)))
M64=(1<<64)-1
TOT=21219033987; PASS=TOT/4; BUF=67108864
# positions READ (log lines: emitted + dropped by the filter) + the buffer, in passes of a quarter of the data
R=dict(main=(1,77652645155),cont=(3,34.166e9/.88),qat=(4,4853408294),ctl1=(1,7762638686),ctl2=(2,7762638686))
pop=np.array([bin(i).count('1') for i in range(65536)],np.uint8)
def sig(x): return 1/(1+np.exp(-x))
class S: pass
def load(name,idx=None,cut=None):
    s=S(); r=np.fromfile(B+f'out/{name}.rec',np.uint8).reshape(-1,32)
    if cut: r=r[cut[0]:cut[1]]
    occ=r[:,:8].copy().view('<u2').reshape(-1,4); s.men=pop[occ].sum(1).astype(int)
    sc=r[:,24:26].copy().view('<i2').ravel().astype(float); blk=r[:,27]==1; res=r[:,26]/2.
    d=np.abs(res-sig(sc/400)); s.w=1-np.clip(4*d**3,0,1)
    t=.5*np.where(blk,1-res,res)+.5*sig(np.where(blk,-sc,sc)/400)
    s.l={}
    for n in NETS:
        o=np.fromfile(B+f'out/{name}.{n}',np.float32).astype(float)
        if cut: o=o[cut[0]:cut[1]]
        s.l[n]=(sig(o)-t)**2
    s.l['judge']=(s.l['c1']+s.l['c2'])/2
    N=len(r); new=np.zeros(N,bool); new[0]=True; new[1:]=(s.men[1:]>s.men[:-1])|(r[1:,26]!=r[:-1,26]); 
    s.vis={k:np.zeros(N,int) for k in R}; s.ctlres=np.full(N,-1)
    if idx:
        L=[tuple(map(int,x.split())) for x in open(B+'data/'+idx+'.idx')]
        src=order.index(idx) if idx in order else None
        at=0; V={}
        if src is not None:
            want=','.join(f'{src}:{c}' for c,_ in L)
            for k,(seed,rd) in R.items():
                V[k]=list(map(int,subprocess.run([T,'visits','--counts',B+'counts','--seed',str(seed),'--read',str((rd+BUF)/PASS),'--chunks',want],capture_output=True,text=True,check=True).stdout.split()))
        for j,(c,n) in enumerate(L):
            new[at]=True
            if src is not None:
                mix=((src*0x9E3779B9)&M64)^((c*0x85EBCA6B)&M64); i=np.arange(n)%4; rel=(i-mix%4)%4   # rel = the visit number (mod 4) that takes it
                s.ctlres[at:at+n]=rel
                for k in R: v=V[k][j]; s.vis[k][at:at+n]=v//4+(rel<v%4)
            at+=n
        assert at==N,(at,N)
    s.g=np.cumsum(new)-1; s.n=N; s.full=s.vis['main']+s.vis['cont']+s.vis['qat']; s.small=np.maximum(s.vis['ctl1'],s.vis['ctl2']); return s
def join(a):
    s=S(); off=0; G=[]
    for x in a: G.append(x.g+off); off+=x.g[-1]+1
    s.g=np.concatenate(G)
    for k in ('men','w','ctlres','full','small'): setattr(s,k,np.concatenate([getattr(x,k) for x in a]))
    s.l={n:np.concatenate([x.l[n] for x in a]) for n in a[0].l}; s.n=sum(x.n for x in a); return s
def ratio(s,f,j,m=None,weighted=True):
    w=s.w if weighted else np.ones(s.n)
    if m is not None: w=w*m
    a=np.bincount(s.g,w*s.l[f]); b=np.bincount(s.g,w*s.l[j]); A,Bb=a.sum(),b.sum()
    return np.log(A/Bb), ((a/A-b/Bb)**2).sum()
def gap(U,Se,f,j,mu=None,ms=None,weighted=True):
    u,vu=ratio(U,f,j,mu,weighted); s,vs=ratio(Se,f,j,ms,weighted); return 100*(u-s),196*np.sqrt(vu+vs)
