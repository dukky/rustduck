import json,glob,collections
C=collections.Counter();n=nf=0;d=0;tot=0;ch=0;w=0
for f in glob.glob("gen.[0-9]"):
    for l in open(f):
        r=json.loads(l);n+=1;C["arm "+r["arm"]]+=1
        if r.get("d",0)>=.05: d+=1;nf+=r["nfam"]
        if r["arm"]=="chk": ch+=1;w+=r["b"]!=r["m"]
        for q in r["L"]: C[q[0] if q[0]!="fam" else "in" if q[6]>=.03 else "out" if q[6]<=-.01 else "mid"]+=1
print(n,d,"mistakes; fam nodes each",nf/d,"chk",ch,"other",w,C)
