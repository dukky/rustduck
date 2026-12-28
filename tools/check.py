# check.py lo hi nodes file : lines "name opts"; prints loss a move x100 and the paired difference to the first line
import sys,math
from multiprocessing import Pool
from uci import E
from gp import load,base,ev
def job(a):
    global e
    try: e
    except NameError: e=E()
    o,T,n=a; return ev(e,base(o),T,n)[0]
if __name__=='__main__':
    lo,hi,n=map(int,sys.argv[1:4]); T=load(lo,hi); N=len(T); C=[T[i:i+50] for i in range(0,N,50)]; R=None
    with Pool(4) as p:
        for l in open(sys.argv[4]):
            nm,o=(l.split()+[''])[:2]
            L=sum(p.map(job,[(o,c,n) for c in C],1),[]); m=100*sum(L)/N
            if R is None: R=L
            d=[100*(a-b) for a,b in zip(L,R)]; md=sum(d)/N; sd=(sum((x-md)**2 for x in d)/N/N)**.5
            print(f'{nm:14s} {n} n={N} loss {m:.3f} diff {md:+.3f} [{md-1.96*sd:+.3f}, {md+1.96*sd:+.3f}] {o}',flush=True)
