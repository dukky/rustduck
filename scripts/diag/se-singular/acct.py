import sys,json
from lib import Eng
log,limit,a,b=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4])
P=[json.loads(l) for l in open("pos.jsonl")][a:b]
import os
env={"SEDIAG_LOG":log}
if len(sys.argv)>5: env.update(SEDIAG_FORK=sys.argv[5],SEDIAG_ARMS=sys.argv[6])
e=Eng("./diag",env=env)
for p in P:
    e.go(p["pos"],limit)
e.close()
