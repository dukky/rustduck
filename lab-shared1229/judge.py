# judge.py POS JUDGEFILE NODES RESULTS... : judge every move where the arms differ (keeps earlier judgements)
import sys,os
from eng import *
pos,jf,n,*fs=sys.argv[1:]
P=[l.rstrip().split(';')[1] for l in open(pos)]; C=[set() for _ in P]; old=set()
for f in fs:
    for k,l in enumerate(open(f)): C[k].add(l.split()[1])
if os.path.exists(jf): old={tuple(l.split()[:2]) for l in open(jf)}
have={int(k) for k,_ in old}
W=[(k,m) for k,c in enumerate(C) if len(c)>1 or k in have for m in sorted(c) if (str(k),m) not in old]
def job(k,m):
    def r(e): e.new(); p=P[k]; x=e.go(p+(' ' if ' moves ' in p else ' moves ')+m,f'nodes {n}'); return (k,m,-x[1] if x[4] else 0)
    return r
R=pool([(0,job(*w)) for w in W],8,lambda:Eng('./main-bin',[('Hash',64)]))
open(jf,'a').write(''.join('%d %s %d\n'%r for r in R)); print('judged',len(R),flush=True)
