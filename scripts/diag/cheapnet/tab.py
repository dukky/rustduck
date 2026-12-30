import numpy as np,sys
exec(open('cls.py').read().split("fold=")[0])
m,w,u=margins(pred)
# LMR look by itself (its child decides by the node rule)
p=pred;ok=p!=NO
def one(mm,ww,s,rate):
    s=s&(mm>=0)
    if s.sum()<300: return 9999,0,0
    o=np.argsort(-mm[s]);c=np.cumsum(ww[s][o]);n=np.arange(1,len(o)+1);z=np.where(c<=rate*n)[0]
    if not len(z) or z[-1]<100: return 9999,0,0
    return int(mm[s][o][z[-1]]),z[-1]+1,c[z[-1]]
d=np.where(ok,p,0).astype(np.int64)
look_m=np.where(ok&(kind==3),np.abs(np.where(d>=hi,d-hi,lo-d)),-10**6);look_w=(d>=hi)!=(raw>=hi)
# node rule for children after a look, too
d2=np.where(ok,p+(v2-raw),0).astype(np.int64)
nm=np.where(kind==3,np.where(ok&(k2==1),d2-hi2,-10**6),np.where(ok&(kind==1),d.astype(np.int64)+corr-hi,-10**6)); nw=np.where(kind==3,v2<hi2,v<hi)
qm=np.where(ok&(kind==0),d+corr-hi,-10**6);qw=v<hi
for rate in(.001,.003,.01,.02):
    T=[];sk=0;wr=0;M={}
    for name,mm,ww in(('qs',qm,qw),('rfp',nm,nw),('look',look_m,look_w)):
        r=[one(mm,ww,cap==c,rate) for c in range(8)]
        M[name]=[x[0] for x in r]
        t=np.array(M[name])[cap]
        T.append(mm>=t)
    q=T[0]; n=T[1]; l=T[2]
    skip=np.where(kind==3,l&n,q|n)
    wrong=np.where(kind==3,(look_w|nw)&skip,((qw&q)|(nw&n))&skip)
    print(rate,M,'skipped %.1f%% (qs %.1f rfp %.1f child %.1f) wrong %.3f per 100'%(100*skip.mean(),100*q.mean(),100*(n&(kind==1)).mean(),100*(l&n).mean(),100*wrong.mean()))
