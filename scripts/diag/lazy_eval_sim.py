"""Lazy-eval refit, step 1: replay the online gain tables over a dump (d.bin, RDDUMP=d.bin) and write f.npy.
Needs numpy. Step 2 is lazy_eval_fit.py."""
import numpy as np
NO=-2**31
d=np.fromfile('d.bin',dtype=np.int32).reshape(-1,16)
N=len(d)
L=[c.tolist() for c in d.T]
site,depth,fl,pr,raw,se,hi,alpha,src,aux,cap,mk,fr,to,pc,stm=L
T=np.zeros(1<<14).tolist(); B=np.zeros(1<<14).tolist(); 
S=[0.0]*400; C=[0]*400; R=[0.0]*400; NN=[0]*400
out=np.zeros((N,7),dtype=np.float32)
for i in range(N):
    p=aux[i]>>8
    ok= pr[i]!=NO and cap[i]!=15 and p>0
    if ok:
        r=to[i] if stm[i]==1 else to[i]^56
        k=(mk[i]*8+cap[i])*64+r
        b=(stm[i]*64+fr[i])*64+to[i]
        dl=-raw[i]-pr[i]
        dc=max(-600,min(600,dl))
        t1=T[k]; t2=B[b]
        res=dc-t1
        o=out[i]; o[0]=1;o[1]=t1;o[2]=t2;o[3]=S[p]/(C[p]+1) ;o[4]=R[p-1];o[5]=C[p];o[6]=dl
        if src[i]!=3:
            T[k]+=(dc-t1)/32; B[b]+=(res-t2)/16
            S[p]+=res; C[p]+=1
        r2=res
    else: r2=0.0
    if site[i]!=2:
        R[p]=r2; S[p+1]=0.0; C[p+1]=0
np.save('f.npy',out)
