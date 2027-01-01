"""Ranks of the committed predictions and rivals against stage 1 of cheap-inputs (128 columns, one seed, 100 million positions)."""
import random,subprocess,itertools
R='/Users/andreasholley/dev/stockfish-challenge'
t=subprocess.run(['git','-C',R,'show','13ab11cb:research/discover-inputs/results/predictions.tsv'],capture_output=True,text=True).stdout.splitlines()
h=t[0].split('\t'); P={l.split('\t')[0]:dict(zip(h,l.split('\t'))) for l in t[1:]}
T={'rel':(4.18,4.70),'pairs':(1.51,1.58),'xray':(.246,.502),'files-M':(1.12,1.61),'files-L':(.79,.81),'files-S':(.49,.69),'king-L':(.55,.83),'mob-L':(.73,.83),'loose-L':(.68,.63),'ctrl-L':(.19,.31)}
def ranks(v):
    o=sorted(range(len(v)),key=lambda i:v[i]); r=[0]*len(v); i=0
    while i<len(o):
        j=i
        while j<len(o) and v[o[j]]==v[o[i]]: j+=1
        for k in range(i,j): r[o[k]]=(i+j-1)/2
        i=j
    return r
def sp(a,b):
    x,y=ranks(a),ranks(b); m=(len(x)-1)/2; d=(sum((p-m)**2 for p in x)*sum((q-m)**2 for q in y))**.5
    return sum((p-m)*(q-m) for p,q in zip(x,y))/d if d else 0
ten=list(T); seven=[k for k in ten if k not in('rel','pairs','files-M')]; r=random.Random(1)
val=lambda k,c: float(P[k][c]) if c!='rows_x_columns' or k!='x' else 0
for nm,S in(('ten',ten),('seven blind',seven)):
    for v in (0,1):
        y=[T[k][v] for k in S]; print(nm,'truth on','HV'[v])
        for c in('B_raw_H','B_raw_V','B_less_twin_H','active','rows','rows_x_columns'):
            x=[val(k,c) for k in S]; s=sp(x,y); n=20000
            p=sum(sp(x,r.sample(y,len(y)))>=s-1e-9 for _ in range(n))/n
            b=sorted(sp([x[i] for i in ix],[y[i] for i in ix]) for ix in ([r.randrange(len(S)) for _ in S] for _ in range(4000)))
            print('  %-15s %+.2f  by luck %.3f  bootstrap [%+.2f, %+.2f]'%(c,s,p,b[100],b[3899]))
        if v==0:
            for c in('active','rows','rows_x_columns'):
                d=[]
                for _ in range(4000):
                    ix=[r.randrange(len(S)) for _ in S]; yy=[y[i] for i in ix]
                    d.append(sp([val(S[i],'B_raw_H') for i in ix],yy)-sp([val(S[i],c) for i in ix],yy))
                d.sort(); print('  method less',c,'[%+.2f, %+.2f]'%(d[100],d[3899]),'share above 0: %.2f'%(sum(z>0 for z in d)/4000))
print('ranks (method, truth H):',{k:(int(a)+1,int(b)+1) for k,a,b in zip(ten,ranks([-val(k,'B_raw_H') for k in ten]),ranks([-T[k][0] for k in ten]))})
# seed noise of the truth: 0.1 and 0.2 points on each gain
for sd in(.1,.2):
    for nm,S in(('ten',ten),('seven',seven)):
        z=sorted(sp([val(k,'B_raw_H') for k in S],[T[k][0]+r.gauss(0,sd) for k in S]) for _ in range(4000)); print('truth shaken by',sd,nm,'[%+.2f, %+.2f]'%(z[100],z[3899]))
S=[k for k in ten if k!='rel']
for v in(0,1):
    y=[T[k][v] for k in S]; print('nine without relations, truth','HV'[v],{c:round(sp([val(k,c) for k in S],y),2) for c in('B_raw_H','active','rows','rows_x_columns')})
