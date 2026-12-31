import random,numpy as np,csv,os,sys
f=np.fromfile(os.path.expanduser('~/rustduck-data/val-g19.bin'),np.uint8).reshape(-1,32); n=len(f)
random.seed(7); st=[b for b in range(0,n-200,200)]; random.shuffle(st); st=sorted(st[:1000])
ix=np.concatenate([np.arange(b,b+200) for b in st]); r=f[ix]
sc=r[:,24:26].copy().view('<i2')[:,0].astype(float); res=r[:,26].astype(float)/2; stm=r[:,27]
s=np.where(stm==1,-1,1); sg=lambda x:1/(1+np.exp(-np.clip(x,-40,40)))
S=sg(sc*s/400); R=.5+(res-.5)*s; U=.5*S+.5*R
occ=r[:,:8].copy().view('<u8')[:,0]; pc=np.array([bin(int(o)).count('1') for o in occ])
# game borders: result change or piece count rises, or block start
nb=np.zeros(len(ix),bool); nb[::200]=True; nb[1:]|=(pc[1:]>pc[:-1])|(res[1:]!=res[:-1]); game=np.cumsum(nb)-1; block=np.arange(len(ix))//200
N={}
for r_ in csv.DictReader(open('rank-nets.tsv'),delimiter='\t'):
    p=f"trk/bout/{r_['net']}.txt"
    if os.path.exists(p): N[r_['net']]=(np.array([float(l[2:]) for l in open(p) if l.startswith('V ')]),float(r_['val']))
def scale(v,y):
    lo,hi=1e-3,5e-2;g=.618;F=lambda k:((sg(v*k)-y)**2).mean()
    for _ in range(35):
        a,b=hi-g*(hi-lo),lo+g*(hi-lo)
        if F(a)<F(b):hi=b
        else:lo=a
    return (lo+hi)/2
