import sys
from an import *
def red(D,sig='mhcvicxk',minus=''):
    """reduction in plies from chosen signals: m table, x extra, h history, c cut, v wasPV, i improving, k check"""
    s=set(sig)-set(minus);d=np.minimum(D['d'],63);m=np.minimum(D['idx'],63)
    r=np.zeros(len(d))
    if 'm' in s:r=r+T[d,m]
    if 'x' in s:r=r+1143*((D['d']>=5)&(D['idx']>=7))
    if 'h' in s:r=r-1040*D['good']
    if 'c' in s:r=r+2240*D['cut']
    if 'v' in s:r=r-1024*D['waspv']
    if 'i' in s:r=r+304*(1-D['imp'])
    if 'k' in s:r=r-963*D['chk']
    return r/1024
def qthr(x,w,share):
    """threshold t so that weight of x>=t is share"""
    o=np.argsort(-x,kind='stable');c=np.cumsum(w[o])/w.sum();i=np.searchsorted(c,share)
    return x[o[min(i,len(o)-1)]]
rng=np.random.default_rng(1)
def policy(D,r,a=37.5,l=3.5,depths=range(1,9),jit=True):
    """per depth: each rule keeps its order but with r, thresholds refit; union share as today"""
    N=len(r);out=np.zeros(N,bool);w=D['w']
    for d in depths:
        s=np.where(D['d']==d)[0]
        if len(s)<50:continue
        W=w[s];dec=D['dec'][s];e=1e-6*rng.random(len(s))
        sc={2:np.where(D['chk'][s]==1,-1e9,-D['ev'][s]+a*r[s])+e, 4:np.sqrt(np.maximum(-D['loss'][s],0)/17)*1.0+r[s]+e-1e9*(D['loss'][s]>=0)}
        if d<=3: sc[1]=D['idx'][s]+l*r[s]+e
        sh={b:W[(dec&b)>0].sum()/W.sum() for b in sc};tot=W[dec>0].sum()/W.sum()
        lo,hi=0.5,1.6
        for _ in range(18):
            f=(lo+hi)/2;u=np.zeros(len(s),bool)
            for b in sc:
                if sh[b]>0:u|=sc[b]>=qthr(sc[b],W,min(1,sh[b]*f))
            if W[u].sum()/W.sum()<tot:lo=f
            else:hi=f
        out[s]=u
    return out
def rep(D,P,name,base=None):
    w=D['w'];mask=(D['d']<=8)
    r=[]
    for lo,hi in((1,1),(2,3),(4,8),(1,8)):
        s=mask&(D['d']>=lo)&(D['d']<=hi);q=s&P
        r.append('%5.1f%% %.4f %.4f %.2f'%(100*w[q].sum()/w[s].sum(),100*(w*D['beatF'])[q].sum()/w[q].sum(),100*(w*D['beatP'])[q].sum()/w[q].sum(),(w*D['nP'])[q].sum()/w[q].sum()))
    print('%-26s'%name,' | '.join(r))
if __name__=='__main__':
    D=load(sys.argv[1]);print('rows',len(D['w']),'games',len(set(D['g'])))
    print('per band (d1, d2-3, d4-8, all): pruned share, beats alpha at full depth %, as played %, nodes per pruned move')
    rep(D,D['dec']>0,'today')
    rep(D,policy(D,0*D['w']),'refit, no signals')
    rep(D,policy(D,red(D)),'reduced depth, all')
    for k,n in dict(h='history',c='cut node',v='was PV',i='improving',m='move number',k='check',x='extra').items():
        rep(D,policy(D,red(D,minus=k)),'  without '+n)
    for k,n in dict(h='history',c='cut node',v='was PV',i='improving',m='move number',k='check').items():
        rep(D,policy(D,red(D,sig=k)),'  only '+n)
    r=red(D);q=r.copy()
    for d in range(1,9):
        s=np.where(D['d']==d)[0]
        for m in range(1,64):
            t=s[D['idx'][s]==m];q[t]=r[t][rng.permutation(len(t))]
    rep(D,policy(D,q),'  same r, dealt at random')
