import sys; lim=sys.argv[1]; sys.argv=['x']
from dt_sweep import *
e=E('./dt_tune2',64); D=e.opts
base=run(e,lim); print(lim,'base',sum(x[0] for x in base))
for s in [dict(LmrExtra1024=1024,LmrCheck1024=1024,LmrPriority1024=1024,LmrChildEval1024=1024,LmrNotImproving1024=0),dict(LmrNotImproving1024=0),dict(XProbcutTtBound=1),dict(XLmrPv1024=1024),dict(XLmrPv1024=1024,TtPvLmr1024=0),dict(TtPvLmr1024=0),dict(XGoodCapHistMul=64),dict(XGoodCapHistMul=1024),dict(XGoodCapHistMul=0),dict(XQuietContFix=1),dict(SeeQuietMaxDepth=6),dict(XCastleBonus=3000),dict(SeeQuietMaxDepth=7),dict(PawnHistCoupledPct=200)]:
    for k,v in s.items(): e.set(k,v)
    r=run(e,lim)
    for k in s: e.set(k,D[k][0])
    print(s,cmp(base,r),flush=True)
