# positions from quick games of main; every legal move valued by main (2k nodes, near-best ones 60k)
import random,sys,math
from multiprocessing import Pool
from uci import E
P=lambda x:1/(1+math.exp(-max(-3000,min(3000,x))/300))
def job(a):
    k,fen,seed=a; r=random.Random(seed); global e
    try: e
    except NameError: e=E(16)
    base='fen '+' '.join(fen.split()[:4])+' 0 1'; ms=[]; stop=r.randint(4,90)
    pos=lambda ms:base+(' moves '+' '.join(ms) if ms else '')
    for _ in range(stop):
        m,c=e.go(pos(ms),2000)
        if len(m)<4 or c is None or abs(c)>900: return None
        ms.append(m)
    m,c=e.go(pos(ms),20000)
    if len(m)<4 or c is None or abs(c)>600: return None
    L=e.legal(pos(ms))
    if len(L)<2: return None
    def val(m,n):
        b,s=e.go(pos(ms+[m]),n)
        if s is None: s=0   # no legal reply: mate or stalemate, checked by the parent score
        return P(-s)
    V={x:val(x,2000) for x in L}; top=max(V.values())
    near=[x for x in L if V[x]>top-.06 or x==m]
    for x in near: V[x]=val(x,60000)
    b=max(V[x] for x in near)
    for x in L:
        if x not in near: V[x]=min(V[x],b)
    return k,pos(ms),V
if __name__=='__main__':
    n=int(sys.argv[1]); random.seed(1228); b=[l.split(';')[0].strip() for l in open('uho.epd')]; f=random.sample(b,n)
    with Pool(4) as p, open('pos.txt','w') as o:
        for r in p.imap_unordered(job,[(i,x,i) for i,x in enumerate(f)],4):
            if r: o.write(f'{r[0]}|{r[1]}|'+' '.join(f'{m}:{v:.5f}' for m,v in r[2].items())+'\n'); o.flush()
