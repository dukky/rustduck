"""an.py FILE...: per file, write FILE.json with per-position savings for a rule grid."""
import gzip,sys,json,bisect
KS=[1,2,3,4]; MS=[0,25,50,75,100,150,200,300,400]
def union(iv):
    iv.sort(); s=0; e=-1
    for a,b in iv:
        if a>=e: s+=b-a; e=b
    return s
def cls(f): # material third, improving n/a: (men>=22, table-static gap >=60, cut node)
    return (f[11]>=22)*4+(f[7]>=60)*2+f[10]
for fn in sys.argv[1:]:
    out=[]; cur=None
    def flush():
        if not cur or not cur['n']: return
        r={'i':cur['i'],'nodes':cur['n'],'P':cur['P'],'rule':{},'cls':{},'etc':{}}
        for lo in (0,1):
            for k in KS:
                for m in MS:
                    for d0 in (2,4,6):
                        q=[f for f in cur['N'] if f[4]==lo and f[5]<=k and f[6]>=m and f[3]>=d0]
                        if d0==2:
                            for c in range(8):
                                qc=[f for f in q if cls(f)==c]
                                r['cls'][f'{lo},{k},{m},{c}']=(sum(f[2]-f[1] for f in qc),len(qc),sum(f[12] for f in qc))
                        r['rule'][f'{lo},{k},{m},{d0}']=(union([(f[1],f[2]) for f in q]),len(q),sum(f[12] for f in q))
        for d0 in range(2,13):
            q=[f for f in cur['E'] if f[3]>=d0]
            r['etc'][d0]=(union([(f[1],f[2]) for f in q]),len(q),sum(f[5] for f in q))
        out.append(r)
    for l in gzip.open(fn,'rt'):
        t=l[0]
        if t=='#': flush(); cur=dict(i=int(l[2:]),N=[],E=[],P={},n=0)
        elif t in 'NE': cur[t].append([0]+[int(x) for x in l[2:].split()])
        elif t=='P': a=l[2:].split(); cur['P'][a[0]]=(int(a[1]),int(a[2]))
        elif t=='Q': cur['n']=int(l.split()[6])
    flush(); json.dump(out,open(fn+'.json','w'))
