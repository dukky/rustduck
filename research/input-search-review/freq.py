import sys,struct; sys.argv=['x']; 
import groups as g
def spear(a,b):
    def rk(v):
        o=sorted(range(len(v)),key=lambda i:v[i]); r=[0]*len(v)
        for i,j in enumerate(o): r[j]=i
        return r
    x,y=rk(a),rk(b); n=len(x); m=(n-1)/2
    return sum((p-m)*(q-m) for p,q in zip(x,y))/sum((p-m)**2 for p in x)
for f in ('s-pst.bin','s-rel.bin'):
    G,t=g.groups(f); big={k:v for k,v in G.items() if v[1]>=5000}
    print(f,len(big),'rank corr gain~cases',round(spear([v[0] for v in big.values()],[v[1] for v in big.values()]),3))
    near=lambda k:-max(k[2],abs(k[3]))
    for nm,key in (('sieve gain',lambda k:big[k][0]),('cases only',lambda k:big[k][1]),('cases, steps of one square only',lambda k:big[k][1]*(max(k[2],abs(k[3]))==1)),('pawn+any, near, cases',lambda k:big[k][1]*((k[0][1]==0 or k[1][1]==0) and max(k[2],abs(k[3]))<=2)),('gain per case',lambda k:big[k][0]/big[k][1])):
        o=sorted(big,key=lambda k:-key(k))[:100]; L=[g.label(k) for k in o]
        print('  top100 by',nm,{l:L.count(l) for l in set(L)})
    o=sorted(big,key=lambda k:-big[k][0])
    print('  top100: with a pawn',sum(k[0][1]==0 or k[1][1]==0 for k in o[:100]),'share all',round(sum(k[0][1]==0 or k[1][1]==0 for k in big)/len(big),2),'; share of total gain in top100',round(sum(big[k][0] for k in o[:100])/sum(v[0] for v in big.values()),3))
    ng=[v for v in big.values()]; print('  groups with negative gain',sum(v[0]<0 for v in ng))
# machine's choice: active facts a position
recs={r[0]:r for r in struct.iter_unpack('<I7f',open('s-pst.bin','rb').read())}
ids=[i[0] for i in struct.iter_unpack('<I',open('pst20k.ids','rb').read())]
cases=next(iter(recs.values()))[6]
print('cases',cases,'active a side: machine 20k',sum(recs[i][1] for i in ids)/cases)
allp=sorted(recs,key=lambda i:-recs[i][1]); top=set(allp[:20000])
print('overlap with the 20,000 most frequent',len(top&set(ids)),'their active',sum(recs[i][1] for i in top)/cases)
lab={}
from collections import Counter
C=Counter();A=Counter();Z=Counter();ZA=Counter()
for i in recs:
    x,y=g.unpair(i//3); k=((x//384,x//64%6),(y//384,y//64%6),abs(y%8-x%8),(y%64)//8-(x%64)//8,i%3); lab[i]=g.label(k); Z[lab[i]]+=1; ZA[lab[i]]+=recs[i][1]/cases
for i in ids: C[lab[i]]+=1;A[lab[i]]+=recs[i][1]/cases
print('machine 20k by label',dict(C),{k:round(v,1) for k,v in A.items()}); print('all facts',dict(Z),{k:round(v,1) for k,v in ZA.items()})
