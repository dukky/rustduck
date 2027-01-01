import numpy as np, os
KEEP=int(os.environ.get('KEEP','10'))
MC='id0 id1 idx mv truth v0 v1 cost r ctd cts ctb cse first cls kind se qh qc cap see imp ttpv chk_in ttd chk men best pk fl tl vic zone dto dd pawn left oth ans rk to frm code nodes'.split()
M={c:i for i,c in enumerate(MC)}
NC='id0 id1 root depth high pv cut alpha se raw ttd tts ttb ply n white hang hmc se2 z'.split()
N={c:i for i,c in enumerate(NC)}
def load(name,x=False):
    m=np.memmap(name+'.m',np.int16,'r'); C=45 if name[0]=='h' else 44; m=m[:len(m)//C*C].reshape(-1,C)  # names in h: builds that also write their own mark
    dt=np.dtype([('h',np.int16,20),('b',np.uint8,64)]+([] if name[:2]=='hk' else [('x',np.uint8,1024)]))  # hk: logged with RUSTDUCK_LTNOX=1, without the net's activations
    n=np.memmap(name+'.n',dt,'r',shape=(__import__('os').path.getsize(name+'.n')//dt.itemsize,))
    h=np.array(n['h']); g=np.array(open(name+'.r').read().split(),int)
    i=m[:,0].astype(int)+(m[:,1].astype(int)<<15)-1
    ok=(h[np.minimum(i,len(h)-1),N['root']]<=len(g))&(i<len(h)); ok&=g[np.minimum(h[np.minimum(i,len(h)-1),N['root']],len(g))-1]%10<KEEP
    m,i=np.array(m[ok]),i[ok]
    if C==45: m=np.delete(m,42,1)
    return m,i,h,g,n
