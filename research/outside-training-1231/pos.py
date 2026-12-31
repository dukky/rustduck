import sys, numpy as np
P='pnbrqk'
def fen(r):
    occ=int.from_bytes(r[:8],'little'); sq=['']*64; k=0
    for s in range(64):
        if occ>>s&1:
            v=(r[8+k//2]>>(4*(k%2)))&15; k+=1; c=P[v&7]; sq[s]=c if v&8 else c.upper()
    o=[]
    for rk in range(7,-1,-1):
        e=0; l=''
        for f in range(8):
            c=sq[rk*8+f]
            if c: l+=(str(e) if e else '')+c; e=0
            else: e+=1
        o.append(l+(str(e) if e else ''))
    return '/'.join(o)+(' w' if r[27]==0 else ' b')+' - - 0 1'
if __name__=='__main__':
    D='/Users/andreasholley/rustduck-data/kb64a-mix/'
    with open('big.fen','w') as o:
        for f,n in (('val-g19.bin',75000),('val-t80-mar.bin',75000)):
            b=open(D+f,'rb').read(); N=len(b)//32
            off=(len(b)-N*32)
            idx=np.linspace(0,N-1,n).astype(int)
            for i in idx: o.write(fen(b[i*32:i*32+32])+'\n')
