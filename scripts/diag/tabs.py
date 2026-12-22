exec(open('shares.py').read().split("grp={}")[0])
r=lambda s:np(s); full=lambda s:np(s)+9*(s%2)
def w(name,fn): open(name,'w').write('\n'.join(''.join('%x'%fn(f,o) for o in range(30)) for f in range(30)))
# q4: the queen table of queen-routing-2026-12-21 (faced material only)
w('q4.tab',lambda f,o:(2+(full(f)>=28)) if f%2 else int(np(f)>=8))
g={}
off=0
for (fq,oq),(a,b) in {(0,0):(3,2),(1,1):(3,2),(1,0):(2,1),(0,1):(2,1)}.items():
    it=[((f,o),x) for (f,o),x in c.items() if (f%2,o%2)==(fq,oq)]
    ca=cuts([(np(f),x) for (f,o),x in it],a)
    near=lambda d,k:d[min(d,key=lambda z:abs(z-k))]
    for i in range(a):
        sub=[(np(o),x) for (f,o),x in it if ca[np(f)]==i]; cb=cuts(sub,b)
        for f in range(30):
            for o in range(30):
                if (f%2,o%2)==(fq,oq) and near(ca,np(f))==i: g[f,o]=off+i*b+near(cb,np(o))
    off+=a*b
w('fine2.tab',lambda f,o:g[f,o])
S=Counter()
for k,x in c.items(): S[g[k]]+=x
print([round(100*S[i]/T,1) for i in range(16)])
# q4 with other edges: no faced queen split at 6 (one rook or two minors stay low), faced queen at 23
w('q4e.tab',lambda f,o:(2+(full(f)>=23)) if f%2 else int(np(f)>=6))
