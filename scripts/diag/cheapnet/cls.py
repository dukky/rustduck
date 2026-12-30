import numpy as np,sys
F=24
a=np.fromfile(sys.argv[1],dtype=np.int32).reshape(-1,F)
kind,depth,lo,hi,v,raw,stale,none,pred,parent,rows,cap,mk,ply=a[:,:14].T
k2,lo2,hi2,v2=a[:,18:22].T; N=len(a); NO=2**31-1
corr=np.where(kind==3,0,v-raw)
truth=np.where(v>=hi,1,np.where(v<=lo,-1,0))
def margins(p):
    ok=p!=NO; d=np.where(ok,p+corr,0).astype(np.int64)
    up=np.where(ok&(kind!=2),d-hi,-10**6); dn=np.where(ok&(kind!=2),lo-d,-10**6)
    d2=np.where(ok,p+(v2-raw),0).astype(np.int64)
    s2=np.maximum(np.where(ok,d2-hi2,-10**6),np.where(ok,lo2-d2,-10**6))
    s2=np.where(k2==-1,10**6,np.where(k2==2,-10**6,s2)); m1=np.maximum(up,dn); m3=kind==3
    t2=np.where(v2>=hi2,1,np.where(v2<=lo2,-1,0)); w2=np.where(d2>=hi2,t2!=1,t2!=-1)&(k2!=-1)
    w1=np.where(up>=dn,truth!=1,truth!=-1)
    return np.where(m3,np.minimum(m1,s2),m1),np.where(m3,w1|w2,w1),up>=dn
fold=(np.arange(N)//5000)%2
q=cap==0
print('quiet %.1f%% of evals'%(100*q.mean()))
for nm,p in(('parent+gain',pred),('stale',stale)):
    ok=p!=NO
    for l,s in(('quiet',q),('capture',~q)):
        e=np.abs(p-raw)[ok&s]; print(nm,l,'error 50/90/99/99.9',np.percentile(e,[50,90,99,99.9]).astype(int))
def fit(ms,rate,lab):
    # one margin per class, set on one half and scored on the other
    tot=0;wr=0
    for f in(0,1):
        for k in(0,1,3):
            for c in range(8):
                for m,w,u in ms:
                    for side in(0,1):
                        s=(kind==k)&(cap==c)&(u==side)&(m>=0)
                        A=s&(fold==f);B=s&(fold!=f)
                        if A.sum()<500: continue
                        o=np.argsort(-m[A]);ww=np.cumsum(w[A][o]);n=np.arange(1,len(o)+1)
                        z=np.where(ww<=rate*n)[0]
                        if not len(z): continue
                        t=m[A][o][z[-1]]+(1 if rate==0 else 0)
                        h=B&(m>=t); tot+=h.sum(); wr+=(w&h).sum()
    print('%-28s wrong allowed %.2f%%: skipped %.1f%% of evals, wrong %.3f%% of those = %.3f per 100 evals'%(lab,100*rate,100*tot/N,100*wr/max(1,tot),100*wr/N))
P=margins(pred);T=margins(stale)
J=(np.minimum(np.where(P[2]==T[2],P[0],-10**6),T[0]),P[1],P[2])
for r in(0,.001,.003,.01,.03): 
    fit([P],r,'parent+gain'); fit([T],r,'stale relations'); fit([J],r,'both agree')
m,w,u=P
s=(m>=50)&q
print('the rule of 22 Dec (50, quiet moves, cuts and child looks): skipped %.1f%%, wrong %.2f%% = %.2f per 100 evals'%(100*(s&(u|(kind==3))).mean(),100*w[s&(u|(kind==3))].mean(),100*(s&w&(u|(kind==3))).mean()))
for t in(50,100): 
  for k,l in((0,'qs cut'),(1,'rfp'),(3,'child')):
    x=(m>=t)&q&(u|(kind==3))&(kind==k); e=(pred+corr-v)[x&~w]
    print(t,l,'share %.1f%% wrong %.2f%%'%(100*x.mean(),100*w[x].mean()),'| score handed up is too low by, right ones, mean %.0f'%(np.mean(np.maximum(0,-(e-t)))),' too high in %.1f%%'%(100*np.mean(e-t>0)))
