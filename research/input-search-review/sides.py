import groups as g
for f in('s-pst.bin','s-rel.bin'):
    G,t=g.groups(f); big={k:v for k,v in G.items() if v[1]>=5000}
    o=sorted(big,key=lambda k:-big[k][0])
    print(f); [print('  %2d %.2e %8d %s [%s]'%(i+1,big[k][0],big[k][1],g.name(k),g.label(k))) for i,k in enumerate(o[:12])]
    # within steps of one and of two squares, same two men: do attacks still stand out once frequency is fixed?
    import collections
    r=sorted(big,key=lambda k:big[k][1]); pos={k:i for i,k in enumerate(r)}; n=0;w=0
    for i,k in enumerate(r):
        if g.label(k)!='attack': continue
        c=[x for x in r[max(0,i-25):i+26] if g.label(x)=='other' and x[0][1]!=5 and x[1][1]!=5 and (x[0][1]==0)+(x[1][1]==0)==(k[0][1]==0)+(k[1][1]==0)]
        for x in c: n+=1; w+=big[k][0]>big[x][0]
    print('  attack above an "other" group of like frequency and as many pawns: %.2f of %d'%(w/n,n))
