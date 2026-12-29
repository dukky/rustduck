# solve.py POS OUT BIN THREADS "nodes N"|"movetime T" [Opt=val ...]
import sys,os
from eng import *
pos,out,b,t,lim,*o=sys.argv[1:]; t=int(t)
P=[l.rstrip().split(';') for l in open(pos)]
def job(p):
    def r(e): e.new(); return e.go(p,lim)
    return r
R=pool([(0,job(p)) for _,p in P],int(os.environ.get('PAR',max(1,8//t))),lambda:Eng('./'+b,[('Hash',int(os.environ.get('HASH',64))),('Threads',t),('Move Overhead',0)]+[x.split('=') for x in o]))
open(out,'w').write(''.join(f'{i} {" ".join(map(str,r))}\n' for (i,_),r in zip(P,R)))
print(out,'nodes',sum(r[2] for r in R)//len(R),'time',sum(r[3] for r in R)/len(R),'depth',round(sum(r[4] for r in R)/len(R),2),flush=True)
