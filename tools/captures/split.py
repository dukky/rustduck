import struct,array,math,statistics as S
sg=lambda x:1/(1+math.exp(-max(-9000,min(9000,x))/400))
for n in ('g19','mar','decq'):
    x=open(n+'.bin','rb').read(); F=[l.split()[1:] for l in open(n+'.F')]
    E={t:array.array('f',open(f'{n}.{t}','rb').read()) for t in ('s1','s2','cap')}
    L={}
    for w in (0,1):  # dump white's or mover's side
        L[w]={t:[] for t in E}
        for i in range(40000):
            r=x[i*32:i*32+32]; sc=struct.unpack('<h',r[24:26])[0]; T=.5*r[26]/2+.5*sg(sc); f=-1 if (w and r[27]) else 1
            for t in E: L[w][t].append((sg(f*E[t][i])-T)**2)
    w=min((0,1),key=lambda w:sum(L[w]['s1'])); L=L[w]
    print(n,'mover-side dump' if w else 'white-side dump','loss s1 %.6f'%(sum(L['s1'])/40000))
    for name,g in (('all',lambda f:1),('no sound capture',lambda f:f[0]!='check' and f[2]=='0'),('sound capture available',lambda f:f[0]!='check' and f[2]=='1'),('  of these best move noisy',lambda f:f[0]!='check' and f[2]=='1' and f[3]=='1')):
        I=[i for i in range(40000) if g(F[i])]; m={t:sum(L[t][i] for i in I)/len(I) for t in E}
        d=[L['cap'][i]-L['s1'][i] for i in I]; se=S.stdev(d)/len(d)**.5
        J=[i for i in I if F[i][0]!='check']; dist={}
        for t in E:
            dist[t]=S.median(abs(sg(E[t][i]*(-1 if (not w and x[i*32+27]) else 1))-sg(int(F[i][4]))) for i in J)
        print(f'  {name:28s} {len(I):6d} s1 {m["s1"]:.5f} s2 {100*(m["s2"]/m["s1"]-1):+.2f}% cap {100*(m["cap"]/m["s1"]-1):+.2f}% +- {196*se/m["s1"]:.2f}  median win-chance distance to search, points: '+' '.join(f'{t} {100*dist[t]:.2f}' for t in E))
