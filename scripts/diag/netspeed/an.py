#!/usr/bin/env python3
"""an.py [-a] FILES... A/B ... : log ratio per node of A over B, paired by round; t interval over fresh-process blocks.
Blocks where the two processes got different amounts of 2 MB pages are dropped (-a keeps them)."""
import glob, json, math, statistics as st, sys
def tc(df):
    z=1.959964
    return z+(z**3+z)/(4*df)+(5*z**5+16*z**3+3*z)/(96*df**2)+(3*z**7+19*z**5+17*z**3-15*z)/(384*df**3)
A=sys.argv[1:]; keep="-a" in A; A=[a for a in A if a!="-a"]
fs=[a for a in A if a.endswith(".json")]; ps=[a for a in A if not a.endswith(".json")]
B=[]
for f in fs:
    r=json.load(open(f)); B+=r["blocks"]; ev=r["events"]
names=sorted(B[0]["huge"])
print(len(B),"blocks of",len(B[0]["rounds"]),"rounds")
for n in names:
    x=[q[n] for b in B for q in b["rounds"]]
    print(f"{n:8} nodes {x[0][0]}", *(f"{e} {st.median(v[i+1]/v[0] for v in x):.4g}" for i,e in enumerate(ev)), "huge", sorted(b["huge"][n] for b in B)[:4])
def ci(d): return f"{st.mean(d):+.2f}±{tc(len(d)-1)*st.stdev(d)/math.sqrt(len(d)):.2f}" if len(d)>2 else "-"
for p in ps:
    ab=[x.split("/") for x in p.split("+")]; o=[]; nb=0
    for i,e in enumerate(ev):
        d=[]
        for k in B:
            v=[]
            for a,b in ab:
                if keep or k["huge"][a]==k["huge"][b]:
                    v+= [100*math.log((q[a][i+1]/q[a][0])/(q[b][i+1]/q[b][0])) for q in k["rounds"]]
            if v: d.append(st.mean(v))
        nb=len(d); o.append(f"{e} {ci(d)}")
        if i==0 and len(d)>3: o.append(f"(median {st.median(d):+.2f})")
    print(f"{p:14} n={nb:2}"," | ".join(o))
