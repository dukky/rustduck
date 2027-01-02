import struct,random
from pathlib import Path
d=Path('tmp/fit/8388608'); arms=['base','lanes','pm-add','pm-cross']
def rd(s,a,v):
    b=(d/f'{s}-{a}.{v}').read_bytes(); x=struct.unpack(f'<{len(b)//8}d',b); return [sum(x[i:i+16]) for i in range(0,len(x),16)]
R={(s,a,v):rd(s,a,v) for s in(1,2) for a in arms for v in 'VH'}
rng=random.Random(7)
for v in 'VH':
    n=len(R[1,'base',v]); print(v,n,'blocks')
    idx=[[rng.randrange(n) for _ in range(n)] for _ in range(1000)]
    for a,b in (('lanes','base'),('pm-add','base'),('pm-cross','base'),('pm-cross','lanes'),('pm-cross','pm-add'),('pm-add','lanes')):
        g=lambda s,I:100*(1-sum(R[s,a,v][i] for i in I)/sum(R[s,b,v][i] for i in I))
        al=range(n); m=sorted((g(1,I)+g(2,I))/2 for I in idx)
        print(f'{a:9} v {b:7} s1 {g(1,al):+.2f} s2 {g(2,al):+.2f} mean {(g(1,al)+g(2,al))/2:+.2f} [{m[25]:+.2f},{m[974]:+.2f}]')
