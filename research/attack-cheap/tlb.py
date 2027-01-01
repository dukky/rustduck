import numpy as np, collections, sys
a=np.fromfile(sys.argv[1],dtype=np.uint32); n=len(a); i=0; seq=[]
while i<n:
    t=a[i]
    if t==0xFFFFFFFF: i+=1
    elif t==0xFFFFFFFE:
        m=int(a[i+8]); i+=9; seq.append(a[i:i+2*m]); i+=2*m
    else:
        m=int(a[i+4]); i+=5; seq.append(a[i:i+m]); i+=m
seq=np.concatenate(seq)[:3000000]
# decode rows: pair index q = row//10, victim = row%10 ; from-block by FROM table
def reach(k,s):
    f,r=s%8,s//8; out=[]
    for t in range(64):
        df,dr=t%8-f,t//8-r; af,ar=abs(df),abs(dr); diag=af==ar and af>0; line=(af==0)!=(ar==0)
        on={0:af==1 and dr==1 and 0<r<7,6:af==1 and dr==-1 and 0<r<7,1:af*ar==2,2:diag,3:line,4:diag or line,5:(diag or line) and af<=1 and ar<=1}[k]
        if on: out.append(t)
    return out
pairs=[]  # pair -> from block id
blocks=[]
for c in range(2):
    for k in range(6):
        for s in range(64):
            m=reach(6 if c==1 and k==0 else k,s); b=len(blocks); blocks.append((c,k,s,len(m))); pairs+= [b]*len(m)
pairs=np.array(pairs); assert len(pairs)==7504
P=7504; q=seq//10; v=seq%10
bl=pairs[q]; first=np.searchsorted(pairs,np.arange(len(blocks)),side='left'); nth=q-first[bl]; size=np.array([b[3] for b in blocks])
f=np.bincount(bl,minlength=len(blocks)); dens=f/np.maximum(size,1); o=np.argsort(-dens,kind='stable'); start=np.zeros(len(blocks),int); start[o]=np.concatenate([[0],np.cumsum(size[o])[:-1]])
vf=np.bincount(v,minlength=10); vo=np.argsort(-vf); vr=np.empty(10,int); vr[vo]=np.arange(10); print('victim shares',(vf/len(v)).round(3))
U=np.bincount(seq,minlength=75040); ro=np.argsort(-U,kind='stable'); rr=np.empty(75040,int); rr[ro]=np.arange(75040)
orders={'file (now)':seq,'attackers by use':(start[bl]+nth)*10+v,'victim first':vr[v]*P+q,'victim first, attackers by use':vr[v]*P+start[bl]+nth,'all by use':rr[seq]}
def lru(x,cap):
    d=collections.OrderedDict(); miss=0
    for y in x.tolist():
        if y in d: d.move_to_end(y)
        else:
            miss+=1; d[y]=1
            if len(d)>cap: d.popitem(last=False)
    return miss/len(x)
for n_,s in orders.items():
    pg=s//8
    c=np.sort(np.bincount(pg))[::-1]; cs=np.cumsum(c)/len(pg)
    print(f"{n_:32s} 4K pages for 90%: {np.searchsorted(cs,.9)}, 99%: {np.searchsorted(cs,.99)}; misses a row: 32 pages {lru(pg,32):.3f}, 64 {lru(pg,64):.3f}, 512 {lru(pg,512):.3f}, 1024 {lru(pg,1024):.3f}; 2M: 8 pages {lru(s//4096,8):.3f} 16 {lru(s//4096,16):.3f}")
