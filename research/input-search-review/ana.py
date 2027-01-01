import freq0 as f,groups as g,pickg
L=[l.split('\t') for l in open('price.tsv')][1:]; L=[[float(x) for x in l] for l in L]
inv={}
G,t=g.groups('s-pst.bin'); big={k:v for k,v in G.items() if v[1]>=5000}
for k in G: inv[pickg.code(k)]=k
for nm,a in (('best 60',L[:60]),('40 of rank 61-1000',L[60:100]),('40 frequent, rank >1000',L[100:])):
    s=[sum(l[i] for l in a) for i in range(2,8)]
    print(nm,'pred shared %.1f actual %.1f | pred own %.1f actual %.1f | full-sample price %.1f, material out %.1f'%tuple(s), '; actual>0 in',sum(l[3]>0 for l in a),'of',len(a))
print('rank corr predicted/actual (140 groups):',round(f.spear([l[2] for l in L],[l[3] for l in L]),2),' sieve gain/actual:',round(f.spear([G[inv[int(l[0])]][0] for l in L],[l[3] for l in L]),2), ' cases/actual', round(f.spear([l[1] for l in L],[l[3] for l in L]),2))
for l in L[:14]: print(g.name(inv[int(l[0])]),g.label(inv[int(l[0])]),[round(x,1) for x in l[1:]])
C={int(a):(float(b),float(c)) for a,b,c in (l.split('\t') for l in open('curv.tsv'))}
r=sorted(c[1] for k,c in C.items() if c[0]>500); print('curvature ratio over groups, 5/50/95%:',[r[int(len(r)*q)] for q in (.05,.5,.95)],len(r))
top=sorted(big,key=lambda k:-big[k][0])[:100]; print('mean ratio, best 100',sum(C.get(pickg.code(k),(0,1))[1] for k in top)/100)
for l in ('attack','pawn pair','through one','other'):
    x=[C[pickg.code(k)][1] for k in big if g.label(k)==l and C.get(pickg.code(k),(0,))[0]>500]; print('  ',l,round(sum(x)/len(x),2))
for fn in ('s-pst.bin','s-rel.bin'):
    G2,t=g.groups(fn); b2={k:v for k,v in G2.items() if v[1]>=5000 and C.get(pickg.code(k),(0,))[0]>200}
    for nm,key in (('as is',lambda k:b2[k][0]),('by own curvature',lambda k:b2[k][0]/C[pickg.code(k)][1])):
        o=sorted(b2,key=lambda k:-key(k))[:100]; q=[g.label(k) for k in o]; print(fn,nm,{l:q.count(l) for l in set(q)})
