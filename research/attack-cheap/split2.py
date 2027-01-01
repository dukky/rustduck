#!/usr/bin/env python3
"""split2.py FILE...: like split.py, but per position and variant the mean of the cheapest third over all rounds
(other load only adds time); 95% range by jackknife over groups of rounds."""
import sys, statistics as st, collections, math
C=collections.defaultdict(dict); N={}; E={}; names={}; R=[]
for f in sys.argv[1:]:
    for l in open(f):
        p=l.split('\t')
        if p[0]=='#': N[int(p[1])]=int(p[2]); E[int(p[1])]=int(p[3]); continue
        i,r,k,v,ns=map(int,p[:5]); C[k,i][f,r]=ns; names[k]=v
        if (f,r) not in C['r',0]: C['r',0][f,r]=1; R.append((f,r))
nodes=sum(N.values()); ev=sum(E.values()); ks=sorted(names)
def low(k,keep):
    t=0
    for i in N:
        v=sorted(C[k,i][x] for x in keep); t+=st.mean(v[:max(1,len(v)//3)])
    return t/nodes
def est(keep):
    a={k:low(k,keep) for k in ks}; b=st.mean(a[k] for k in ks if names[k]==names[ks[0]]); return {k:a[k]/b*100-100 for k in ks}|{'b':b}
G=min(12,len(R)); full=est(R); J=[est([x for j,x in enumerate(R) if j%G!=g]) for g in range(G)]
def se(f): v=[f(j) for j in J]; m=st.mean(v); return 2.2*math.sqrt((G-1)/G*sum((x-m)**2 for x in v))
print(f"{len(R)} rounds, {nodes} nodes, {ev/nodes:.3f} evaluations a node, {full['b']:.1f} ns a node")
for k in ks: print(f"variant {names[k]}: {full[k]:+.2f} +-{se(lambda j:j[k]):.2f} %  {full[k]/100*full['b']*nodes/ev:+.1f} ns an evaluation")
for a,c in zip(ks,ks[1:]): print(f"   {names[a]} to {names[c]}: {full[a]-full[c]:+.2f} +-{se(lambda j:j[a]-j[c]):.2f}")
