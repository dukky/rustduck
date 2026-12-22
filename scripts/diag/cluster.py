import sys,random
# cluster.py <log> <out.tab>: 16 groups -> 4 experts from the cross-group losses
L=[l.split()[1:] for l in open(sys.argv[1]) if l.startswith('cross')]
n=[float(x[0]) for x in L]; t=[[float(y) for y in x[1:]] for x in L]; K=16
ex=[[t[i][j]/n[i]-t[i][i]/n[i] for j in range(K)] for i in range(K)]
N=sum(n)
print('share%',[round(100*x/N,1) for x in n]); print('excess loss x1e-6 of row group under column expert')
for r in ex: print(' '.join('%6d'%(x*1e6) for x in r))
# quadratic model: one merged expert at the weighted mean of its groups
d=[[ (n[i]*ex[i][j]+n[j]*ex[j][i])/(n[i]+n[j]) for j in range(K)] for i in range(K)]
def cost(a):
    c=0
    for g in range(4):
        m=[i for i in range(K) if a[i]==g]; s=sum(n[i] for i in m)
        for x in range(len(m)):
            for y in range(x): c+=n[m[x]]*n[m[y]]*d[m[x]][m[y]]/s
    return c/N*1e6
best=[]
for s in range(300):
    r=random.Random(s); a=[r.randrange(4) for _ in range(K)]; c=cost(a); imp=True
    while imp:
        imp=False
        for i in range(K):
            for g in range(4):
                o=a[i]
                if g!=o:
                    a[i]=g; e=cost(a)
                    if e<c-1e-9: c=e; imp=True
                    else: a[i]=o
    best.append((c,a))
best.sort(key=lambda x:x[0]); c,a=best[0]
ren={}; a=[ren.setdefault(x,len(ren)) for x in a]
print('model cost learned %.1f'%c,a)
s4=[0]*4+[1]*3+[2]+[1]*2+[2]*2+[3]*4
print('nearest to s4 %.1f'%cost(s4),s4,' all in one %.1f'%cost([0]*K))
print('random %.1f'%(sum(cost([random.Random(z*99+i).randrange(4) for i in range(K)]) for z in range(50))/50))
print('expert shares',[round(100*sum(n[i] for i in range(K) if a[i]==g)/N,1) for g in range(4)])
f=open('fine.tab').read().split()
open(sys.argv[2],'w').write('\n'.join(''.join(str(a[int(x,16)]) for x in r) for r in f))
