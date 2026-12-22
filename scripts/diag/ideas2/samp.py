import random,sys,os
P='pnbrqk'
def fen(r):
    occ=int.from_bytes(r[:8],'little'); b=['']*64; n=0
    for s in range(64):
        if occ>>s&1:
            c=r[8+n//2]>>(4*(n&1))&15; n+=1; ch=P[c&7]; b[s]=ch if c&8 else ch.upper()
    rows=[]
    for k in range(7,-1,-1):
        o='';e=0
        for f in range(8):
            c=b[k*8+f]
            if c: o+=(str(e) if e else '')+c; e=0
            else: e+=1
        rows.append(o+(str(e) if e else ''))
    return '/'.join(rows)+(' b' if r[27] else ' w')+' - - 0 1'
rng=random.Random(5)
for name,n in(('own',60000),('t80',20000)):
    N=os.path.getsize(name+'.bin')//32
    with open(name+'.bin','rb') as f,open(name+'.fen','w') as g:
        for i in sorted(rng.sample(range(N),n)):
            f.seek(i*32); r=f.read(32); g.write(fen(r)+'\n')
