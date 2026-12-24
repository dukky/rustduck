from opt import *
import json
# development games are those finished or begun by 12:20 UTC; the rest is held out
def devmask(s): return (s.g<3008)|((s.g>=4000)&(s.g<4006))
def terms(s,names): return sum(TODAY[k]*s.f[k] for k in names)
def lin(s):
    l1,l2=np.log(s.d.depth.values),np.log(s.d.idx.values); return np.c_[np.ones(len(l1)),l1,l2,l1*l2]
def smooth(s,v,m):   # weighted least squares of v on the table's own form
    A=lin(s); w=np.sqrt(s.wt)[m]; return np.linalg.lstsq(A[m]*w[:,None],v[m]*w,rcond=None)[0]
def fitfrom(s,base,names,m,n0,q0,starts,l2=0.004,steps=(2240,1024,512,256)):
    C={k:s.center(s.f[k]) for k in names}; reg=lambda th:l2*sum((v/1024)**2 for v in th.values()); val=lambda rr:s.equal(rr,m,n0)[0]/q0
    out=[]
    for start in starts:
        th={k:float(start.get(k,0)) for k in names}; cur=base+sum(th[k]*C[k] for k in names); best=val(cur)+reg(th)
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
        out.append((best,th,cur))
    return min(out,key=lambda x:x[0])
if __name__=='__main__':
    s=Set('data3/a'); dev=devmask(s); print('dev',s.hi[dev].sum(),'held-out so far',s.hi[~dev].sum())
    drop=lambda ks:s.raw-s.center(terms(s,ks))
    M=['child-','child+','static-','static+']
    fam={'margins, all old terms kept':([],M),'margins replace near':(['near'],M),'margins replace near,cut,hist,prio':(['near','cut','history','priority'],M),
     'margins replace all terms':(list(TODAY),M),'margins+pv+waspv replace all':(list(TODAY),M+['pv','waspv']),'margins+see replace all':(list(TODAY),M+['see<0']),
     'margins+cut replace all':(list(TODAY),M+['cut']),'margins+slow+table replace all':(list(TODAY),M+['slow','ct_low','ct_high'])}
    gs=np.unique(s.g[dev]); folds=np.array_split(np.random.default_rng(2).permutation(gs),4)
    S0=[{}, {'child-':-1500,'static-':1500}]
    for nm,(dr,fs) in fam.items():
        base=drop(dr); res=[]
        for fo in folds:
            te=np.isin(s.g,fo)&dev; tr_=dev&~te; n0,q0=s.nm(s.raw,tr_); b,th,rr=fitfrom(s,base,fs,tr_,n0,q0,S0); q,q1,o=test(s,rr,te); res.append((q,q1))
        res=np.array(res); n0,q0=s.nm(s.raw,dev); b,th,rr=fitfrom(s,base,fs,dev,n0,q0,S0)
        print('%-36s in %+.1f%% cross-checked %+.1f%% %s'%(nm,100*(b-1),100*(res[:,0].sum()/res[:,1].sum()-1),(100*(res[:,0]/res[:,1]-1)).round(0)),{k:round(v/1024,2) for k,v in th.items() if v},flush=True)
