# play.py out.jsonl a b  name:nodes:opt=val,opt=val ...   one search per position, budget list nodes comma separated by '/'
import sys,json,os
from lib import Eng
out,a,b=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]); P=[]
for fn in ("pos.jsonl","pos2.jsonl"):
    if os.path.exists(fn): P+=[json.loads(l) for l in open(fn)]
P=P[a:b]; f=open(out,"a")
for spec in sys.argv[4:]:
    name,nodes,opts=(spec.split(":")+[""])[:3]
    e=Eng(os.environ.get("ENG","./pol"),opts=dict(o.split("=") for o in opts.split(",") if o),hash=64)
    for n in nodes.split("/"):
        for p in P:
            r=e.go(p["pos"],("depth "+n[1:]) if n[0]=="d" else "nodes "+n)
            f.write(json.dumps(dict(arm=name,n=n,i=p["i"],m=r["move"],d=r.get("depth"),s=r.get("score"),t=r["total"]))+"\n")
    f.flush(); e.close()
