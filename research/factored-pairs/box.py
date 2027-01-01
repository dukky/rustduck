import array,sys
H=256; fl=[c for c in range(H) if 64<=c%128<96]; oth=[c for c in range(H) if c%128<64]; rest=[c for c in range(H) if c%128>=96]
names='ownP,ownN,ownB,ownR,ownQ,ownK,enP,enN,enB,enR,enQ,enK'.split(',')
for f in sys.argv[1:]:
    o=array.array('h',open(f,'rb').read()); print(f,'share of ordinary piece weights at 127 (>=100), columns: pairs lanes | relation lanes | rest')
    for g in range(12):
        rows=[(k*768+g*64+s)*H for k in range(8) for s in range(64)]
        out=[]
        for cs in (fl,oth,rest):
            a=[abs(o[r+c]) for r in rows for c in cs]; out.append(f'{100*sum(x>=127 for x in a)/len(a):5.2f} ({100*sum(x>=100 for x in a)/len(a):5.2f}) mean {sum(a)/len(a):4.1f}')
        print(f'{names[g]:5}',' | '.join(out))
