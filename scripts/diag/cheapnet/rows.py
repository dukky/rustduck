import sys,collections
T=collections.defaultdict(lambda:[0,0,0]); tw=[0,0,0]; tot=[0,0,0]; U=0
C=collections.defaultdict(lambda:[0,0,0])
for l in open(sys.argv[1]):
    p=l.split()
    if l.startswith('DIAG'): U=int(p[6])
    if not l.startswith('ROW'): continue
    w=['gone','came','active'].index(p[1]); n=int(p[6])*(16 if w==2 else 1)
    T[p[2],p[3],p[4]][w]+=n; tot[w]+=n
    if p[5]=='1': tw[w]+=n; C['twin '+''.join(sorted((p[2],p[3])))][w]+=n
print('per update: gone %.2f came %.2f changed %.2f active %.2f'%(tot[0]/U,tot[1]/U,(tot[0]+tot[1])/U,tot[2]/U))
print('twins: changed %.2f%% active %.2f%%'%(100*(tw[0]+tw[1])/(tot[0]+tot[1]),100*tw[2]/tot[2]))
def sh(name,f):
    g=[sum(v[i] for k,v in T.items() if f(*k)) for i in range(3)]
    print('%-34s changed %5.1f%%  active %5.1f%%  turnover %.2f'%(name,100*(g[0]+g[1])/(tot[0]+tot[1]),100*g[2]/tot[2],(g[0]+g[1])/max(1,g[2])))
sh('king guards own men',lambda a,v,o:a=='K' and o=='own')
sh('king attacks enemy men',lambda a,v,o:a=='K' and o!='own')
sh('own guards own (all)',lambda a,v,o:o=='own')
sh('enemy',lambda a,v,o:o!='own')
for k in 'PNBRQK':
    for o in('own','enemy'): sh('attacker %s %s'%(k,o),lambda a,v,x:a==k and x==o)
for k in 'PNBRQ':
    for o in('own','enemy'): sh('victim %s %s'%(k,o),lambda a,v,x:v==k and x==o)
print('--- cells'); 
for k,v in sorted(T.items(),key=lambda x:-x[1][0]-x[1][1])[:60]:
    print('%s->%s %-5s changed %5.2f%% active %5.2f%%'%(*k,100*(v[0]+v[1])/(tot[0]+tot[1]),100*v[2]/tot[2]))
for k,v in C.items(): print(k,'changed %.2f%% active %.2f%%'%(100*(v[0]+v[1])/(tot[0]+tot[1]),100*v[2]/tot[2]))
