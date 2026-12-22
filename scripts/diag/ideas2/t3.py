import gzip,random
def L(f):
    d={}
    for l in gzip.open(f,'rt'):
        if l[0]=='#': i=int(l[2:])
        elif l[0]=='Q': q=list(map(int,l.split()[1:])); d[i]=q
    return d
T={a:L(f't{a}.gz') for a in ('0','100','u')}
def r(q): return 100*q[1]/max(1,q[0])
I=sorted(set.intersection(*[set(t) for t in T.values()])); print(len(I))
for a,t in T.items(): print(a,'first-quiet share %.2f'%(100*sum(t[i][1] for i in I)/sum(t[i][0] for i in I)),'quiets before cut %.3f'%(sum(t[i][2] for i in I)/sum(t[i][0] for i in I)),'malus %.3f'%(sum(t[i][3] for i in I)/sum(t[i][4] for i in I)))
for a,b in (('100','0'),('100','u'),('u','0')):
    x=[r(T[a][i])-r(T[b][i]) for i in I]; m=sum(x)/len(x); sd=(sum((v-m)**2 for v in x)/(len(x)-1))**.5/len(x)**.5
    print(a,'-',b,'%.2f +- %.2f points'%(m,1.96*sd))
