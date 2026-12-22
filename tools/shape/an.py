import json,math,statistics as st,sys,glob,os
for f in sorted(glob.glob(os.path.expanduser("~/agent-runs/shape/[bc]*.json"))+glob.glob(os.path.expanduser("~/agent-runs/shape/modes.json"))):
    d=json.load(open(f))
    for p,bl in d.items():
        print(os.path.basename(f),p,sum(map(len,bl)),"rounds")
        names=list(bl[0][0])
        for n in names:
            if n=="main": continue
            x=[];ins=[]
            for b in bl:
                x.append(st.mean(100*math.log(r[n][1]/(r["main"][1] if n=="dup" else math.sqrt(r["main"][1]*r["dup"][1]))) for r in b))
                ins+=[100*math.log(r[n][2]/r["main"][2]) for r in b]
            k=len(x); t={2:12.7,3:4.3,4:3.18,5:2.78,6:2.57}.get(k,2.3)
            ci=t*st.stdev(x)/math.sqrt(k) if k>1 else 99
            print(f"  {n:10s} cycles {st.mean(x):+6.1f} ±{ci:4.1f} log%  median {st.median(x):+6.1f}  instr {st.mean(ins):+6.1f}  Elo {-1.096*st.mean(x):+5.1f}")
