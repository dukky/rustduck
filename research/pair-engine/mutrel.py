import sys
from array import array
W=array('h',open(sys.argv[1],'rb').read()); assert len(W)==75040*512
src=open('pe_mut.py').read(); exec(src[src.index('pairs='):src.index('print(row')] if 'def reach' not in src else src[src.index('def reach'):src.index('print(row')],globals())
two=[x for x in pairs.values() if len(x)==2]; print(len(two),'mutual')
def save(n,X): array('h',X).tofile(open(n+'.bin.rel','wb'))
E={x:2*round(x/2) for x in range(-300,301)}
X=array('h',W)
for a,b in two:
    for i in range(512):
        s=W[512*a+i]+W[512*b+i]; X[512*b+i]=max(-127,min(127,s))-W[512*a+i]
save('clip',X)
V=array('h',[E[x] for x in W]); save('even',V)
X=array('h',V); m=0
for a,b in two:
    for i in range(512):
        t=E[W[512*a+i]+W[512*b+i]]; m=max(m,abs(t)); X[512*b+i]=t-X[512*a+i]
print('most',m); save('mutual',X)
