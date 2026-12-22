import sys,json,math,random,collections
base=sys.argv[1]; J={}
for l in open("judge.jsonl"):
    d=json.loads(l)
    if "e" in d: J[(d["i"],d["m"])]=(d["e"]*100,d["cp"])
R=collections.defaultdict(dict)
for fn in sys.argv[2:]:
    for l in open(fn): d=json.loads(l); R[(d["arm"],d["n"])][d["i"]]=d
arms=sorted({k[0] for k in R}); ns=sorted({k[1] for k in R})
B={n:R.get((base,n),{}) for n in ns}
print("diff vs %s, +=better; points per 100 moves (SF expected score), clipped cp"%base)
for a in arms:
    per=collections.defaultdict(list); pc=collections.defaultdict(list); ch=0;tot=0; dd=0
    for n in ns:
        for i,r in R.get((a,n),{}).items():
            if n[0]=="d": 
                b=B[n].get(i)
                if b: dd+=math.log(r["t"]/b["t"]); tot+=1
                continue
            q=B[n].get(i) if not a.startswith("x") else R[(base,a[1:].split("_")[0])].get(i)
            if not q: continue
            tot+=1; dd+=r["d"]-q["d"]
            if r["m"]!=q["m"]:
                x,y=J.get((i,r["m"])),J.get((i,q["m"]))
                if x is None or y is None: continue
                ch+=1; per[i].append(x[0]-y[0]); pc[i].append(max(-150,min(150,x[1]-y[1])))
            else: per[i].append(0); pc[i].append(0)
    if not tot: continue
    if not per: print("%-14s n %5d geo-mean node ratio %.3f"%(a,tot,math.exp(dd/tot))); continue
    def st(per):
        v=[sum(x)/len(x) for x in per.values()]; m=sum(v)/len(v); s=math.sqrt(sum((x-m)**2 for x in v)/len(v)/len(v)); return m,1.96*s
    m,s=st(per); c,cs=st(pc)
    print("%-14s n %5d changed %5.1f%% dDepth %+.2f | score %+.3f +-%.3f | cp %+.2f +-%.2f"%(a,tot,100*ch/tot,dd/tot,m,s,c,cs))
