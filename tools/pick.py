# pick.py nodes base_opts slot topk log... : each log's topk by tuning loss, rechecked on fresh positions at two node counts
import sys
from multiprocessing import Pool
from check import job
from gp import load,base
def diff(p,T,o,n,R=None):
    C=[T[i:i+50] for i in range(0,len(T),50)]; L=sum(p.map(job,[(o,c,n) for c in C],1),[])
    if R is None: return L
    d=[100*(a-b) for a,b in zip(L,R)]; m=sum(d)/len(d); return m,1.96*(sum((x-m)**2 for x in d))**.5/len(d)
if __name__=='__main__':
    n=int(sys.argv[1]); b=sys.argv[2]; slot=sys.argv[3]; k=int(sys.argv[4]); A=load(0,2400); B=load(2400,9999)
    with Pool(4) as p:
        ra=diff(p,A,b,n); r1=diff(p,B,b,n); r2=diff(p,B,b,25000)
        print('base A',100*sum(ra)/len(ra),'B',100*sum(r1)/len(r1),'B25k',100*sum(r2)/len(r2),len(B),flush=True)
        for f in sys.argv[5:]:
            X=sorted([l.split() for l in open(f)],key=lambda x:(-int(x[0]),float(x[1])))[:k]; Q=[]
            for x in X:
                o=(b+';' if b else '')+slot+'='+x[2]; a=diff(p,A,o,n,ra); u=diff(p,B,o,n,r1); v=diff(p,B,o,25000,r2)
                Q.append((a[0]/2+u[0]/4+v[0]/4,u[0]/2+v[0]/2,x[2])); print(f, 'A %+.3f±%.3f B %+.3f±%.3f B25k %+.3f±%.3f'%(*a,*u,*v),x[2],flush=True)
            print('BEST',f,min(Q)[2],flush=True)
