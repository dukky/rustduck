import collections,random
rows=[];cur=None
for i in range(3):
    for l in open(f'nr{i}.txt'):
        w=l.split()
        if len(w)!=9 or w[0]!='NULL': continue
        _,key,d,c,lead,cut,k,hi,n=w
        if k=='T': cur={'c':int(c),'l':int(lead),'T':(int(hi),int(n)),'key':(i,key)}; rows.append(cur)
        elif cur and cur['key']==(i,key): cur[int(k)]=(int(hi),int(n))
rows=[r for r in rows if all(k in r for k in range(min(5,r['c'])+1))]
print(len(rows))
g=lambda r,k:r[min(k,r['c'])]
for a,b in ((7,50),(50,100),(100,150),(150,300),(300,10**9),(150,10**9)):
    R=[r for r in rows if a<=r['l']<b]; N=len(R)
    w=[sum(g(r,k)[0] and not r['T'][0] for r in R) for k in range(5)]
    c=lambda R,k:sum(g(r,k)[1]+(0 if g(r,k)[0] else r['T'][1]) for r in R)
    s=[100*(c(R,k)/c(R,k-1)-1) for k in range(1,5)]
    bs=[]
    for _ in range(200):
        Q=random.choices(R,k=N); bs.append([100*(c(Q,k)/c(Q,k-1)-1) for k in (1,2,3)])
    q=[(sorted(x[j] for x in bs)[5],sorted(x[j] for x in bs)[194]) for j in range(3)]
    print(f"lead {a}-{b} n {N} wrong cuts per 10,000: {[round(1e4*x/N,1) for x in w]}  cost of each further ply %: {[round(x,1) for x in s]}  95% {[(round(x,1),round(y,1)) for x,y in q]}")
