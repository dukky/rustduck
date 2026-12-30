import numpy as np
exec(open('cls.py').read().split("fold=")[0])

M={'0.1%':([346,370,623,628,773,9**9,9**9,9**9],[251,372,585,517]+[9**9]*4,[214]+[9**9]*7),'0.3%':([296,279,563,554,764]+[9**9]*3,[175,288,584,487]+[9**9]*4,[129]+[9**9]*7),'1%':([228,198,453,475,618]+[9**9]*3,[95,191,547,382]+[9**9]*4,[56]+[9**9]*7),'22 Dec (50, quiet)':([50]+[9**9]*7,)*3,'retry (100, quiet)':([100]+[9**9]*7,)*3}
ok=pred!=NO; p=np.where(ok,pred,0).astype(np.int64)
for nm,(q,r,l) in M.items():
    q,r,l=(np.array(x)[cap] for x in(q,r,l))
    d=p+corr
    child=kind==3
    d2=p+(v2-raw)
    # node decisions (own or the child's after a look)
    qs=ok&(kind==0)&(d-q>=hi); rf=ok&(kind==1)&(d-r>=hi)
    look=ok&child&(np.where(p>=hi,p-hi,lo-p)>=l); cr=look&(k2==1)&(d2-r>=hi2)
    skip=qs|rf|cr
    H=np.where(child,hi2,hi);V=np.where(child,v2,v);P=np.where(child,d2,d);m=np.where(kind==0,q,r)
    wrong=skip&(V<H); short=(H-V)[wrong]
    lw=look&((p>=hi)!=(raw>=hi))
    print('%-20s skipped %.1f%%; node decisions wrong %.3f per 100 evals, by %.0f points on average, together %.1f points per 100 evals; looks wrong %.3f; right cuts hand up %.0f points less than the value'%(nm,100*skip.mean(),100*wrong.mean(),short.mean(),100*short.sum()/N,100*lw.mean(),np.mean((V-np.maximum(P-m,H))[skip&~wrong])))
