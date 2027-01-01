import sys,re
d={};L=None
for l in sys.stdin:
    if l.startswith("== "): L=l.split()[1]; d[L]={}; continue
    m=re.search(r"approx.*: (\d+)",l)
    if m: tot=int(m[1]); continue
    m=re.match(r"\s*([\d.]+)%\s+\S+\s+\S+\s+\[.\] (.*)",l)
    if m: d[L][m[2].strip()[:90]]=float(m[1])/100*tot/(7*60*30000*.513)
ks=list(d); b=d[ks[0]]
names=sorted({n for k in ks for n in d[k]},key=lambda n:-max(abs(d[k].get(n,0)-b.get(n,0)) for k in ks))
print(" ".join(f"{k:>8}" for k in ks))
print(" ".join(f"{sum(d[k].values()):8.0f}" for k in ks),"sum")
for n in names[:22]: print(" ".join(f"{d[k].get(n,0):8.0f}" for k in ks),n)
