import sys; sys.argv=['x']
from dt_sweep import *
import dt_sweep
P[:]=P[::2][:26]
e=E('./dt_tune2',64); D=e.opts; lim='nodes 1000000'
base=run(e,lim); print('base',flush=True)
for s in [dict(LmrNotImproving1024=0),dict(LmrExtra1024=1024,LmrCheck1024=1024,LmrPriority1024=1024,LmrChildEval1024=1024,LmrNotImproving1024=0),dict(SeeQuietMaxDepth=6),dict(XLmrMaxMoves=40),dict(NmpEvalMargin=0),dict(XPruneMateBound=2000),dict(LmrRound1024=300)]:
    for k,v in s.items(): e.set(k,v)
    r=run(e,lim)
    for k in s: e.set(k,D[k][0])
    print(s,cmp(base,r),flush=True)
