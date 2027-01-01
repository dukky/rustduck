import sys,re
d={}
for l in sys.stdin:
    v=re.findall(r"(\d+),([\w.-]+)(?::u)?",l); m=re.search(r" (\S+) (\d+)$",l.rstrip())
    if v and m: d.setdefault(m[1],{})[int(m[2])]={k:int(x) for x,k in v}
E=4*60*30000*.513
b=None; names=sys.argv[1].split(",") if len(sys.argv)>1 else []
for i,(L,r) in enumerate(d.items()):
    x={k:(r[5][k]-r[1][k])/E for k in r[5]}
    b=b or x
    print(f"{names[i] if i<len(names) else L:>14}"," ".join(f"{k} {x[k] if x is b else x[k]-b[k]:+.1f}" for k in x), "cycles %+.1f%%"%(100*(x["cycles"]/b["cycles"]-1)))
