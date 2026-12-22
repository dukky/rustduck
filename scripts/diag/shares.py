import os
b=open(os.path.expanduser('~/rustduck-data/val-g19.bin'),'rb').read()
from collections import Counter
c=Counter()
for i in range(0,len(b),32*12):
    r=b[i:i+32]; n=bin(int.from_bytes(r[:8],'little')).count('1'); k=[[0]*8,[0]*8]
    for j in range(n):
        x=r[8+j//2]>>(4*(j&1))&15; k[x>>3][x&7]+=1
    s=[min(a[1]+a[2],4)*6+min(a[3],2)*2+min(a[4],1) for a in k]
    c[s[1],s[0]]+=1; c[s[0],s[1]]+=1
T=sum(c.values())
def np(s): return 3*(s//6)+5*((s%6)//2)
def cuts(items,k):  # items: (key,weight); k near-equal groups of keys
    w=Counter()
    for a,x in items: w[a]+=x
    tot=sum(w.values()); cum=0; g={}
    for a in sorted(w): g[a]=min(k-1,int((cum+w[a]/2)/tot*k)); cum+=w[a]
    return g
grp={}
for q in (0,1):
    it=[((f,o),x) for (f,o),x in c.items() if f%2==q]
    g=cuts([(np(f),x) for (f,o),x in it],4)
    for a in range(4):
        sub=[((f,o),x) for (f,o),x in it if g[np(f)]==a]
        h=cuts([(np(o)+9*(o%2),x) for (f,o),x in sub],2)
        for (f,o),x in sub: grp[f,o]=q*8+a*2+h[np(o)+9*(o%2)]
    # unseen signatures: nearest seen
def near(f,o):
    if (f,o) in grp: return grp[f,o]
    return grp[min(grp,key=lambda t:(t[0]%2!=f%2)*50+abs(np(t[0])-np(f))*3+abs(np(t[1])+9*(t[1]%2)-np(o)-9*(o%2)))]
open('fine.tab','w').write('\n'.join(''.join('%x'%near(f,o) for o in range(30)) for f in range(30)))
S=Counter(); d={}
for (f,o),x in c.items(): S[grp[f,o]]+=x; d.setdefault(grp[f,o],[]).append((np(f)+9*(f%2),np(o)+9*(o%2)))
for g in range(16): print(g,'%.1f%%'%(100*S[g]/T),'faced npm',(min(a for a,b in d[g]),max(a for a,b in d[g])) if g in d else '', 'own',(min(b for a,b in d[g]),max(b for a,b in d[g])) if g in d else '')
