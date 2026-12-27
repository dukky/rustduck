import random,sys
random.seed(11); G={"high":[], "mid":[], "low":[]}
V=dict(n=3,b=3,r=5,q=9)
for l in open(sys.argv[1]):
    f=l.strip(); m=sum(V.get(c.lower(),0) for c in f.split()[0]); w=f.split()[0]
    g="high" if m>=50 else "low" if 3<=m<=20 else "mid" if 26<=m<=44 else None
    if g: G[g].append(f)
print({k:len(v) for k,v in G.items()},file=sys.stderr)
for i in range(30):
    for g in G: print(g+"\t"+random.sample(G[g],1)[0] if 0 else g+"\t"+G[g].pop(random.randrange(len(G[g]))))
