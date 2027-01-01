import sys,collections,array
a=array.array('I'); a.frombytes(open(sys.argv[1],'rb').read())
i=0;n=len(a); T=[] # updates
ups=0;reb=0;rebrows=0;more=0;src=collections.Counter();hist=collections.Counter();nr=collections.Counter();sq=collections.Counter();look=collections.Counter();adds=subs=0
use=collections.Counter(); seq=[]
game=-1
while i<n:
    t=a[i]
    if t==0xFFFFFFFF: game+=1; i+=1; continue
    if t==0xFFFFFFFE:
        top,fr,kn,fl,at,lk,g,m=a[i+1:i+9]; i+=9
        r=[a[i:i+m],a[i+m:i+2*m]]; i+=2*m
        ups+=1; more+=fl>>2&1
        src['same ply' if fr==0xFFFF else 'parent' if fr==top-1 else 'grandparent' if fr==top-2 else 'further']+=1
        sq[at]+=1; look[lk]+=1
        for p in range(2):
            if fl>>p&1:
                adds+=m-g; subs+=g; nr[m]+=1
                for k,x in enumerate(r[p]): seq.append((x,k>=g))
    else:
        p,mi,g,m=a[i+1:i+5]; i+=5; r=a[i:i+m]; i+=m; reb+=1; rebrows+=m
        for k,x in enumerate(r): seq.append((x,k>=g))
print('updates',ups,'of which for more',more,'rebuilt sides',reb,'rows each',rebrows/max(1,reb))
print('start',dict(src)); print('adds/side',adds/ups/2,'subs/side',subs/ups/2,'rows an update, both sides',len(seq)/ups)
print('squares changed',sorted(sq.items())[:12]); print('pieces looked at mean',sum(k*v for k,v in look.items())/ups)
c=0
for k in sorted(nr):
    c+=nr[k]
    if k in(0,1,2,4,6,8,10,12,16,20,24,32): print(k,round(c/sum(nr.values()),3),end='; ')
print()
use=collections.Counter(x for x,_ in seq); tot=len(seq); s=0
print('distinct rows',len(use))
for j,(x,k) in enumerate(use.most_common()):
    s+=k
    if j+1 in(64,128,256,512,1024,2048,4096,8192,16384): print('top',j+1,round(s/tot,3),end='; ')
print()
# LRU stack distance with a Fenwick tree
import bisect
N=len(seq); tree=[0]*(N+1)
def add(i,v):
    i+=1
    while i<=N: tree[i]+=v; i+=i&-i
def pre(i):
    r=0
    while i>0: r+=tree[i]; i-=i&-i
    return r
last={}; D=[collections.Counter(),collections.Counter()]
B=[32,64,128,256,512,1024,2048,4096,8192,16384,1<<30]
for i,(x,ad) in enumerate(seq):
    j=last.get(x)
    d=1<<29 if j is None else pre(i)-pre(j+1)
    if j is not None: add(j,-1)
    add(i,1); last[x]=i
    D[ad][bisect.bisect_left(B,d+1)]+=1
for ad in(0,1):
    t=sum(D[ad].values()); c=0; print(['subs','adds'][ad],t,end=': ')
    for k,b in enumerate(B): c+=D[ad][k]; print(f'<{b} rows ({b//2} KB) {c/t:.3f}',end='; ')
    print()
