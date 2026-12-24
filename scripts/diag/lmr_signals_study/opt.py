from policy import *
import warnings; warnings.filterwarnings('ignore')
from scipy.optimize import minimize
class Set:
    def __init__(s,prefix):
        e=prep(prefix,True); S,N,cap,ok=replay(e); ok&=((e.f_s>0)|(e.id%16==0)).values
        s.d=d=e[ok].reset_index(drop=True); s.S,s.N,s.cap=S[ok],N[ok],cap[ok]; s.hi=s.S[:,0]>0
        s.wt=d.w.values*np.where(s.hi,1,16.); s.raw=d.raw.values.astype(float); s.g=d.game.values
        i=np.arange(len(d)); R=np.arange(12)
        NN=s.N+np.where((s.S>0)&(R>0),s.N[:,[0]],0); s.NN=np.nan_to_num(NN,nan=0)*s.wt[:,None]
        s.MM=(s.hi[:,None]&(s.S<=0))*s.wt[:,None]; s.i=i
        key=d.depth.clip(3,20).astype(int).values*100+np.minimum(np.log2(d.idx.values)*2,11).astype(int); s.key=np.unique(key,return_inverse=True)[1]
        s.kw=np.bincount(s.key,s.wt)
        s.f=s.features()
    def center(s,v): return v-(np.bincount(s.key,v*s.wt)/s.kw)[s.key]
    def features(s):
        d=s.d; c=lambda x,a,b:np.clip(x.values.astype(float),a,b); f={}
        near=((d.check==0)&(d.child>d.alpha-13)).values
        f['cut']=d.cut.values*1.; f['history']=((d.hpos==1)&(d.exempt==0)).values*1.; f['priority']=d.exempt.values*1.; f['near']=near*1.
        f['waspv']=((d.ttpv==1)&(d.pv==0)).values*1.; f['notimp']=1.-d.improving.values; f['check']=d.check.values*1.; f['pv']=d.pv.values*1.
        f['child-']=c(d.child-d.alpha,-300,0)/100; f['child+']=c(d.child-d.alpha,0,100)/100
        f['static-']=c(d.se-d.alpha,-300,0)/100; f['static+']=c(d.se-d.alpha,0,150)/100
        f['see<0']=(d.see.values<3)*1.; f['ct_low']=((d.cb>0)&(d.cs<=d.alpha)).values*1.; f['ct_high']=((d.cb>0)&(d.cb!=2)&(d.cs>d.alpha)).values*1.
        f['slow']=(d.slow.values>0)*1.; f['hist']=c(d['hist'],-16384,16384)/16384; f['corr']=c(d.corr_se-d.raw_se,-80,80)/80
        g=(d.child-d.raw_se); f['gain']=c(g,-150,100)/100; f['gain-']=c(g,-200,-20)/100; f['gain+']=c(g,-20,80)/100
        f['above']=(d.se>=d.alpha).values*1.
        return f
    def nm(s,rr,m=None):
        r=np.clip((rr+512)//1024,0,s.cap).astype(int); n=s.NN[s.i,r]; q=s.MM[s.i,r]
        return (n,q) if m is None else (n[m].sum(),q[m].sum())
    def equal(s,rr,m,target):
        lo,hi=-5000.,5000.
        for _ in range(13):
            x=(lo+hi)/2
            if s.nm(rr+x,m)[0]>target: lo=x
            else: hi=x
        n,q=s.nm(rr+hi,m); return q+ (n-target)*0,hi
TODAY=dict(cut=2240,history=-1040,priority=-1040,near=-1056,waspv=-1024,notimp=304,check=-963)
def fitpol(s,names,m,start=None,l2=0.004,verbose=False):
    n0,q0=s.nm(s.raw,m); C={k:s.center(s.f[k]) for k in names}
    th={k:0. for k in names}
    steps=[2240,1024,512,256]
    reg=lambda th:l2*sum((v/1024)**2 for v in th.values())
    val=lambda rr:s.equal(rr,m,n0)[0]/q0
    if start is None:
        a=[fitpol(s,names,m,{},l2)]
        if 'cut' in names: a.append(fitpol(s,names,m,{'cut':-2240.},l2))
        return min(a,key=lambda x:x[2])
    th.update(start); cur=s.raw.copy()
    for k,v in start.items(): cur=cur+v*C[k]
    best=val(cur)+reg(th)
    for st in steps:
        for _ in range(4):
            imp=False
            for k in names:
                for sg in (1,-1):
                    while abs(th[k]+sg*st)<=4096:
                        t2=dict(th); t2[k]+=sg*st; rr=cur+sg*st*C[k]; v=val(rr)+reg(t2)
                        if v<best-1e-4: best,th,cur,imp=v,t2,rr,True
                        else: break
            if not imp: break
    return th,cur,best
def test(s,rr,m):
    n0,q0=s.nm(s.raw,m); q,o=s.equal(rr,m,n0); return q,q0,o
if __name__=='__main__':
    s=Set('data3/a'); print(len(s.d),s.hi.sum(),np.unique(s.g))
    allm=np.ones(len(s.d),bool)
    for a in (-3,-2.19,-1.5,-1,-.5,.5,1,2,3): print('cut %+.2f plies, centred: %+.1f%%'%(a,100*(s.equal(s.raw+a*1024*s.center(s.f['cut']),allm,s.nm(s.raw,allm)[0])[0]/s.nm(s.raw,allm)[1]-1)),end='; ')
    print()
    fam={'gain':['gain'],'gain 2 slopes':['gain-','gain+'],'gain+near':['gain','near'],'gain+cut':['gain','cut'],'gain,cut,near':['gain','cut','near'],
     'gain+static+cut+near':['gain','static+','cut','near'],'margins only':['child-','child+','static-','static+','near'],'today retuned':list(TODAY),'today+gain':list(TODAY)+['gain'],
     'today+gain+pv,see,table,slow':list(TODAY)+['gain','pv','see<0','ct_low','ct_high','slow','static+']}
    gs=np.unique(s.g); folds=np.array_split(np.random.default_rng(1).permutation(gs),4)
    for nm,fs in fam.items():
        res=[]
        for fo in folds:
            te=np.isin(s.g,fo); th,rr,b=fitpol(s,fs,~te); q,q0,o=test(s,rr,te); res.append((q,q0))
        res=np.array(res); th,rr,b=fitpol(s,fs,allm)
        print('%-16s in-sample %+.1f%% held-out %+.1f%% per fold %s'%(nm,100*(b-1),100*(res[:,0].sum()/res[:,1].sum()-1),(100*(res[:,0]/res[:,1]-1)).round(0)),{k:round(v/1024,2) for k,v in th.items() if v},flush=True)
