import gzip,math
def L(k):
    d={}
    for a in (0,200):
        for l in gzip.open(f'{k}-{a}.gz','rt'):
            if l[0]=='#': i=int(l[2:])
            elif l[0]=='B':
                d[i]=(l.split()[1],int(l.split(' nodes ')[1].split()[0]),l.split('score ')[1].split(' nodes')[0])
    return d
T={k:L(k) for k in('e0','e8','en')}
for k in('e8','en'):
    I=[i for i in T['e0'] if i in T[k]]; x=[math.log(T[k][i][1]/T['e0'][i][1]) for i in I]; m=sum(x)/len(x); s=1.96*(sum((v-m)**2 for v in x)/(len(x)-1)/len(x))**.5
    print(k,len(I),'nodes to d15 x%.3f [%.3f %.3f]'%(math.exp(m),math.exp(m-s),math.exp(m+s)),'total x%.3f'%(sum(T[k][i][1] for i in I)/sum(T['e0'][i][1] for i in I)),'same move %.1f%%'%(100*sum(T[k][i][0]==T['e0'][i][0] for i in I)/len(I)))
