import json,math,random
from first import longest
G=[json.loads(l) for l in open("games.jsonl")]
# rows: our own moves with score>=1, >5 pieces; one feature set
rows=[]
for gi,g in enumerate(G):
    own=[p for p in g["pl"] if p[3] and p[2] is not None]
    for i in range(10,len(own)):
        p=own[i]
        if p[2]<1 or p[2]>=6 or p[4]<=5: continue
        w=[min(q[2],6) for q in own[i-10:i+1]]
        rows.append((gi,g["r"]==.5,[min(p[2],6),min(p[2],6)**2/6,p[5]/20,p[4]/10,p[2]*p[5]/50],[w[-1]-w[0],w[-1]-w[5],max(w)-min(w),(own[i-10][4]-p[4])/5]))
print(len(rows),"positions",len({r[0] for r in rows}),"games, draw share %.3f"%(sum(r[1] for r in rows)/len(rows)))
def fit(X,y,it=25):
    n=len(X[0]);b=[0.]*n
    for _ in range(it):
        H=[[1e-3*(i==j) for j in range(n)] for i in range(n)];gr=[0.]*n
        for x,t in zip(X,y):
            p=1/(1+math.exp(-max(-30,min(30,sum(a*c for a,c in zip(b,x))))));w=p*(1-p)
            for i in range(n):
                gr[i]+=(t-p)*x[i]
                for j in range(n):H[i][j]+=w*x[i]*x[j]
        A=[H[i]+[gr[i]] for i in range(n)]
        for i in range(n):
            k=max(range(i,n),key=lambda r:abs(A[r][i]));A[i],A[k]=A[k],A[i]
            for r in range(n):
                if r!=i:
                    f=A[r][i]/A[i][i];A[r]=[u-f*v for u,v in zip(A[r],A[i])]
        d=[A[i][n]/A[i][i] for i in range(n)];b=[u+v for u,v in zip(b,d)]
        if max(map(abs,d))<1e-6:break
    return b
R=random.Random(5);rs=[r for r in rows if R.random()<.35]
ids=sorted({r[0] for r in rs});fold={g:R.randrange(5) for g in ids};perm=dict(zip(range(len(rs)),R.sample(range(len(rs)),len(rs))))
def feats(k):
    out=[]
    for i,r in enumerate(rs):
        a=r[2];
        if k=="score":x=a[:2]
        elif k=="score+clock":x=a[:3]+a[4:]
        elif k=="+flat":x=a[:3]+a[4:]+r[3]
        elif k=="+flat shuffled":x=a[:3]+a[4:]+rs[perm[i]][3]
        elif k=="+pieces":x=a
        else:x=a+r[3]
        out.append([1.]+x)
    return out
LL={}
for k in("score","score+clock","+flat","+flat shuffled","+pieces","+pieces+flat"):
    X=feats(k);ll={}
    for f in range(5):
        tr=[i for i,r in enumerate(rs) if fold[r[0]]!=f];b=fit([X[i] for i in tr],[rs[i][1] for i in tr])
        for i,r in enumerate(rs):
            if fold[r[0]]==f:
                p=1/(1+math.exp(-max(-30,min(30,sum(a*c for a,c in zip(b,X[i]))))));s=ll.setdefault(r[0],[0,0]);s[0]-=math.log(p if r[1] else 1-p);s[1]+=1
    LL[k]=ll
def m(k,s):return sum(LL[k][g][0] for g in s)/sum(LL[k][g][1] for g in s)
for k,ref in(("score+clock","score"),("+flat","score+clock"),("+flat shuffled","score+clock"),("+pieces","score+clock"),("+pieces+flat","+pieces")):
    bs=[]
    for _ in range(300):
        s=R.choices(ids,k=len(ids));bs.append(100*(1-m(k,s)/m(ref,s)))
    bs.sort();print("%-16s ll %.4f gain over %-12s %.2f%% [%.2f, %.2f]"%(k,m(k,ids),ref,100*(1-m(k,ids)/m(ref,ids)),bs[7],bs[292]))
