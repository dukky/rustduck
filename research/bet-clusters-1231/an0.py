"""an0.py: query by committee on the 8,419 turns: how often is F at 250,000 wrong where two cheap looks differ; and the flagged rate of the challenger pilot G"""
import json, glob, numpy as np
from eng import ej
P={int(l.split("\t")[0]):l.rstrip("\n").split("\t") for l in open("mist/pos.tsv")}
Q={int(l.split("\t")[0]):l.rstrip("\n").split("\t")[1:] for l in open("pop.tsv")}
S1={r["id"]:r for f in glob.glob("mist/s1.?") for r in map(json.loads,open(f))}; S2={r["id"]:r for f in glob.glob("mist/s2.?") for r in map(json.loads,open(f))}
men=lambda F:sum(c.isalpha() for c in F.split()[0]); I=[i for i in S1 if i in Q]
w=np.array([float(P[i][3]) for i in I]); d1=np.zeros(len(I)); bad=np.zeros(len(I)); m5=np.zeros(len(I))
for j,i in enumerate(I):
    r=S1[i]
    if r["k"]:
        z={x:ej(v) for x,v in r["k"].items()}; d1[j]=max(z.values())-z[r["m"][1]]; b=max(z,key=z.get)
        if Q[i][1] in z: m5[j]=z[b]-z[Q[i][1]]
    if i in S2 and S2[i]["big"] and d1[j]>=.04: s=S2[i]; z={x:ej([v[0][0],v[1][0]]) for x,v in s["j"].items()}; bad[j]=z[s["b"]]-z[s["m"]]>=.05
M=np.array([men(P[i][9]) for i in I]); op=np.array([P[i][2] for i in I]); f5=np.array([Q[i][1]!=S1[i]["m"][1] for i in I]); v25=np.array([Q[i][3]!=Q[i][1] for i in I]); v5=np.array([Q[i][5]!=Q[i][1] for i in I]); v2=np.array([Q[i][3]!=S1[i]["m"][1] for i in I])
u,oi=np.unique(op,return_inverse=True); g=np.random.default_rng(1); B=g.multinomial(len(u),np.ones(len(u))/len(u),1000)
def rt(k):
    a=np.bincount(oi,w*k*bad,len(u)); n=np.bincount(oi,w*k,len(u)); q=(B@a)/(B@n); return "%.2f%% [%.2f, %.2f]"%(100*a.sum()/n.sum(),*np.percentile(100*q,[2.5,97.5]))
for ph,s in (("all",M>0),("middle game",M>=23),("endings",M<23)):
    print(ph,"n",s.sum(),"confirmed mistakes of F at 250k, base",rt(s))
    for n,k in (("F5 != R1.1 at 25k",v25),("F5 != R1.1 at 5k",v5),("F5 != F250",f5),("R1.1 at 25k != F250",v2),("all three agree",~v25&~f5)): print("   %-22s share %.2f holds %.2f of the mistakes, rate %s"%(n,(w*s*k).sum()/(w*s).sum(),(w*s*k*bad).sum()/(w*s*bad).sum(),rt(s&k)))
R=[json.loads(l) for l in open("../bc/p1/G")]; R=[r for r in R if "fen" in r]; print("pilot G",len(R),"flagged >=5", np.mean([r.get("d",0)>=.05 for r in R]), "wants another", np.mean([r.get("b")!=r["m"] for r in R])); print(R[0])
