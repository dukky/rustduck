import numpy as np
MC='id0 id1 idx mv truth v0 v1 cost r ctd cts ctb cse first cls kind se qh qc cap see imp ttpv chk_in ttd chk men best pk fl tl vic zone dto dd pawn left oth ans rk to frm code nodes'.split()
M={c:i for i,c in enumerate(MC)}
NC='id0 id1 root depth high pv cut alpha se raw ttd tts ttb ply n white hang hmc se2 z'.split()
N={c:i for i,c in enumerate(NC)}
def load(name,x=False):
    m=np.fromfile(name+'.m',np.int16); m=m[:len(m)//44*44].reshape(-1,44)
    dt=np.dtype([('h',np.int16,20),('b',np.uint8,64),('x',np.uint8,1024)])
    n=np.memmap(name+'.n',dt,'r',shape=(__import__('os').path.getsize(name+'.n')//dt.itemsize,))
    h=np.array(n['h']); g=np.array(open(name+'.r').read().split(),int)
    i=m[:,0].astype(int)+(m[:,1].astype(int)<<15)-1
    ok=(h[np.minimum(i,len(h)-1),N['root']]<=len(g))&(i<len(h)); m,i=m[ok],i[ok]
    return m,i,h,g,n
