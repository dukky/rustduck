# lightskip.py : of the late moves that today's rules let through, which can go? light tables (nothing asked of attack sets) against the full guide. logs of h-form; held-out games
import sys; files=sys.argv[1]; sys.argv=['x',files]
from forms import *; from head_marks import marks; import add,torch
def b(x,e): return np.searchsorted(np.array(e),x,'right').astype(np.int32)
tr=[view(x) for x in files.split(',')]; W=tr[0][1]; D={k:np.concatenate([d[0][k] for d in tr]) for k in tr[0][0]}; s=(D['code']==0)&(D['chk']==0)&(D['n_depth']<=8); D={k:v[s] for k,v in D.items()}
z,wo=marks(D); te=D['game']%5==0; G_=(D['first']>0)&(D['truth']>0); w=W[np.minimum(D['n_depth'],14).astype(int)]; c=D['cost'].clip(1,3000); i=lambda k:D[k].astype(np.int32); print('rows',len(te),'good',G_.sum())
d=np.minimum(i('n_depth'),8); m=b(D['se'],[-180,-110,-65,-37,-25,-15,-6,0,6,15,30,60]); k=i('pk'); f3=np.where(i('fl')==2,1,i('fl')); t3=np.where(i('tl')==2,1,i('tl')); cl=i('cls')-1; p=b(D['pos'],add.PE); hs=b(D['qh']+D['qc'],[-6000,-3000,-1500,-700,-200,0,1,300,1000,2500,6000,12000])
base=dict(dmK=((d*13+m)*2+i('kind'),234),dpc=((d*12+p)*5+cl,540),hc=(hs*5+cl,65),kto=(k*64+i('to'),384),kft=((k*4+f3)*4+t3,96),dB=(d*8+b(D['best'],add.RE),72),iy=(i('imp')*2+i('ttpv'),4),ec=(b(D['see'],add.EE)*5+cl,55),tt=(b(D['ttd']-D['n_depth'],[-90,-3,0])*(i('ttd')>=0)*8+b(np.where(D['ttd']>=0,D['n_tts'],0),[-150,-60,-20,0,20,60,150]),32))
def fit(T,ep=10):
    o=np.cumsum([0]+[n for _,n in T.values()]); I=torch.from_numpy(np.stack([a+q for (a,_),q in zip(T.values(),o)],1).astype(np.int32)); r=np.nonzero(~te)[0]; y=torch.from_numpy(G_.astype(np.float32)); ww=torch.from_numpy((w**.5).astype(np.float32)); ww/=ww.mean(); B=4096
    E=torch.nn.Embedding(int(o[-1]),1); torch.nn.init.zeros_(E.weight); c0=torch.nn.Parameter(torch.tensor(-2.)); opt=torch.optim.Adam([E.weight,c0],lr=.02); sc=torch.optim.lr_scheduler.OneCycleLR(opt,.03,total_steps=ep*(len(r)//B)+1,pct_start=.1)
    for _ in range(ep):
        q_=torch.from_numpy(np.random.permutation(r))
        for j in range(len(r)//B): q=q_[j*B:(j+1)*B]; l=(torch.nn.functional.binary_cross_entropy_with_logits(E(I[q].long()).sum((1,2))+c0,y[q],reduction='none')*ww[q]).mean()+1e-6*(E.weight**2).sum(); opt.zero_grad(); l.backward(); opt.step(); sc.step()
    with torch.no_grad(): return (E(I.long()).sum((1,2))+c0).numpy(),E.weight.numpy()[:,0],float(c0),o
def show(nm,v):
    r=np.nonzero(te)[0]; o=r[np.argsort(v[r],kind='stable')]; cc=np.cumsum(c[o])/c[r].sum(); gg=np.cumsum((w*G_)[o])/(w*G_)[r].sum(); print(f'{nm:34} good lost at 5/10/15/20/30% of the cost saved:',*[f'{gg[np.searchsorted(cc,q)]*100:5.2f}%' for q in(.05,.1,.15,.2,.3)],flush=True)
torch.set_num_threads(2); np.random.seed(1)
if __name__=='__main__':
    show('full guide (old fit)',z+wo); show('history',(D['qh']+D['qc'])); show('light',fit(base)[0]+wo)
    for q in base: show('light without '+q,fit({a:v for a,v in base.items() if a!=q})[0]+wo)
    at=dict(kv=(k*6+i('vic'),36),kz=(k*6+i('zone')+2,36),g=((k*4+i('fl'))*4+i('tl'),96),lo=(i('left')*4+i('oth'),12)); show('light + attack facts',fit({**base,**at})[0]+wo)
