import struct
def ranks(v):
    o=sorted(range(len(v)),key=lambda i:v[i]); r=[0]*len(v); i=0
    while i<len(o):
        j=i
        while j<len(o) and v[o[j]]==v[o[i]]: j+=1
        for k in range(i,j): r[o[k]]=(i+j-1)/2
        i=j
    return r
def sp(a,b):
    x,y=ranks(a),ranks(b); m=(len(x)-1)/2
    return sum((p-m)*(q-m) for p,q in zip(x,y))/(sum((p-m)**2 for p in x)*sum((q-m)**2 for q in y))**.5
# trained gain on H (cheap-inputs stage 1, against base; the last two added to their own base's gain), families put in, new rows x columns
A={'pairs':(1.51,1,906*64),'pairs4':(1.14,1,906*16),'files-M':(1.12,1,72*64),'files-L':(.79,1,72*16),'files-S':(.49,1,72*16),'bundle-L':(2.0,5,764*16),'all-S':(1.39,4,444*16),'mob-L':(.73,1,256*16),'loose-L':(.68,1,40*16),'king-L':(.55,1,76*16),'ctrl-L':(.19,1,320*16),'xray':(.25,1,20000*64),'rams-H':(.11,0,0),'wings-H':(-.11,0,0),'heads16':(.02,0,0),'pairs+files-M':(1.83,2,978*64),'pairs4+files-R':(1.53,2,906*16+72*48)}
g=[v[0] for v in A.values()]
print('arms',len(A),'rank corr: number of families',round(sp([v[1] for v in A.values()],g),2),' rows x columns',round(sp([v[2] for v in A.values()],g),2))
pawn={k:(('pairs' in k)+('files' in k or k in('bundle-L','all-S')))+(v[1]>1)*.5+(v[1]>0)*.1 for k,v in A.items()}
print('pawn facts in it, then families',round(sp(list(pawn.values()),g),2))
S=[k for k in A if k not in('bundle-L','all-S','pairs+files-M','pairs4+files-R','rams-H','wings-H','heads16')]
print('single families only:',len(S),S)
for f in ('s-pst.bin','s-shuf.bin','s-rel.bin'):
    r=[x for x in struct.iter_unpack('<I7f',open(f,'rb').read())]
    q=sorted((2*x[5]/x[1]/x[6] for x in r),reverse=True); z=sorted((2*x[5]/x[2]/x[6] for x in r),reverse=True)
    print(f,'sum of best 20,000 singles a case: plain n %.2e, reduced n %.2e; all %.2e'%(sum(q[:20000]),sum(z[:20000]),sum(z)))
import random
r=random.Random(1); K=list(A); b=[]
while len(b)<4000:
    s=r.choices(K,k=17)
    try: b.append(sp([A[k][1] for k in s],[A[k][0] for k in s]))
    except ZeroDivisionError: pass
b.sort(); print('families count, 95%% by bootstrap over arms: %.2f to %.2f'%(b[100],b[3899]))
print('10 single families: rows x columns',round(sp([A[k][2] for k in S],[A[k][0] for k in S]),2))
