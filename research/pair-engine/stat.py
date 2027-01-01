
import sys,re
d={}
for l in sys.stdin:
    v=re.findall(r"(\d+),([\w-]+):u",l); m=re.search(r"  (\S) (\d+)$",l.rstrip())
    if v and m: d[m[1],int(m[2])]={k:int(x) for x,k in v}
E=8*60*30000*.513
b=None
for L in "-0123456":
    if (L,9) not in d: continue
    x={k:(d[L,9][k]-d[L,1][k])/E for k in d[L,9]}
    b=b or x
    print(L," ".join(f"{k} {x[k]-b[k]:+.1f}" for k in x), "cycles %% %+.1f"%(100*(x["cycles"]/b["cycles"]-1)))
