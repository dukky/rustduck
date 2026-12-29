import sys,random
L=[]
for l in open(sys.argv[1]):
    a,b=l.split('|'); _,m,p,r,d=a.split(); v={x.split(':')[0]:float(x.split(':')[1]) for x in b.split()}; best=max(v.values())
    L.append([100*(best-v[x]) for x in (m,p,r)]+[m==p,m==r])
def rep(name,Z):
    n=len(Z); f=lambda z:[sum(x[i] for x in z)/len(z) for i in range(3)]; rng=random.Random(1)
    b=sorted((lambda q:q[2]-q[1])(f([Z[rng.randrange(n)] for _ in Z])) for _ in range(2000)); m=f(Z)
    print(f'{name}: {n}; loss (hundredths) main {m[0]:.2f}, picked {m[1]:.2f}, random {m[2]:.2f}; random - picked {m[2]-m[1]:+.2f} [{b[50]:+.2f}, {b[1949]:+.2f}]; move changed: picked {100*sum(not x[3] for x in Z)/n:.0f}%, random {100*sum(not x[4] for x in Z)/n:.0f}%; repaired (loss under half): picked {100*sum(x[1]<x[0]/2 for x in Z)/n:.0f}%, random {100*sum(x[2]<x[0]/2 for x in Z)/n:.0f}%')
rep('all',L); rep('main wrong by 5+',[x for x in L if x[0]>=5]); rep('main wrong by 2+',[x for x in L if x[0]>=2]); rep('main right (<2)',[x for x in L if x[0]<2])
