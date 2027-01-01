# gate.py FILES : (logs of the ungated K, each dropped quiet with the engine's own answer: 6 low, 7 refuted, 8 survives) which quiets, dropped by today's rules, are worth asking the net about? theirs (static value + lately gained) against light and dear tables. share of right survivors kept when so many pass
from forms import *; from head_marks import marks; import add,torch
def b(x,e): return np.searchsorted(np.array(e),x,'right').astype(np.int32)
tr=[view(x) for x in sys.argv[1].split(',')]; W=tr[0][1]; D={k:np.concatenate([d[0][k] for d in tr]) for k in tr[0][0]}
s=np.isin(D['code'],[6,7,8])&(D['chk']==0)&(D['cls']>=4); D={k:v[s] for k,v in D.items()}; z=marks(D)[0]; gain=D['ans']; surv=D['code']==8; ok=surv&(D['truth']>0); false=surv&(D['n_high']==0); te=D['game']%5==0
w=W[np.minimum(D['n_depth'],14).astype(int)]
print('dropped',len(ok),'right survivors',ok.sum(),'false',false.sum(),'by rule',[(c,(D['code']==c).sum(),ok[D['code']==c].sum(),false[D['code']==c].sum()) for c in(6,7,8)],'depth',[(d,ok[D['n_depth']==d].sum()) for d in range(1,9)])
i=lambda k:D[k].astype(np.int32); m=b(D['se'],[-400,-250,-180,-140,-110,-85,-65,-50,-37,-25,-15,-6,3,12,25,45,80]); x=b(D['se']+gain,[-300,-200,-140,-100,-70,-45,-25,-10,0,10,20,30,45,60,80,110,150,220]); gb=b(gain,[-60,-30,-15,-5,3,10,20,30,45,65,90,130,200])
d=np.minimum(i('n_depth'),8); k=i('pk'); f=i('fl'); t=i('tl'); f3=np.where(f==2,1,f); t3=np.where(t==2,1,t)  # without who guards what
pw=i('pawn').clip(0,15)
light=dict(dm=(d*18+m,9*18),kto=(k*64+i('to'),384),kfr=(k*64+i('frm'),384),kft=((k*4+f3)*4+t3,96),kw=(k*16+pw,96),c=(i('cls')-4+2*i('kind')+4*i('imp'),8))
gn=dict(dx=(d*19+x,9*19),kg=(k*14+gb,84)); hist=dict(h=(b(D['qh'],add.HE),14),q=(b(D['qc'],add.HE),14)); at=dict(kv=(k*6+i('vic'),36),kz=(k*6+i('zone')+2,36),e=(b(D['see'],add.EE),11),kft=((k*4+f)*4+t,96)); ctx=dict(B=(b(D['best'],add.RE)*9+d,72),p=(b(D['pos'],add.PE)*9+d,108))
def fit(T,kap=1.0,ep=8):
    o=np.cumsum([0]+[n for _,n in T.values()]); I=torch.from_numpy(np.stack([a+q for (a,_),q in zip(T.values(),o)],1).astype(np.int32)); r=np.nonzero(~te)[0]; y=torch.from_numpy(ok.astype(np.float32)); ww=torch.from_numpy((w**.5*(1+kap*false)).astype(np.float32)); ww/=ww.mean()
    E=torch.nn.Embedding(int(o[-1]),1); torch.nn.init.zeros_(E.weight); c=torch.nn.Parameter(torch.tensor(-5.)); opt=torch.optim.Adam([E.weight,c],lr=.02); st=ep*(len(r)//8192)+1; sc=torch.optim.lr_scheduler.OneCycleLR(opt,.04,total_steps=st,pct_start=.1)
    for _ in range(ep):
        p=torch.from_numpy(np.random.permutation(r))
        for j in range(len(r)//8192): q=p[j*8192:(j+1)*8192]; l=(torch.nn.functional.binary_cross_entropy_with_logits(E(I[q].long()).sum((1,2))+c,y[q],reduction='none')*ww[q]).mean()+1e-6*(E.weight**2).sum(); opt.zero_grad(); l.backward(); opt.step(); sc.step()
    with torch.no_grad(): return (E(I.long()).sum((1,2))+c).numpy(),E.weight.numpy()[:,0],float(c),o
def show(nm,v):
    r=np.nonzero(te)[0]; o=r[np.argsort(-v[r],kind='stable')]; a,f_,aw=np.cumsum(ok[o]),np.cumsum(false[o]),np.cumsum((ok*w)[o]); j=lambda q:int(q/100*len(o)); print(f'{nm:30}',*[f'{q}%: {a[j(q)]/a[-1]*100:3.0f}/{aw[j(q)]/aw[-1]*100:3.0f} f{f_[j(q)]/a[j(q)]:.2f}' for q in(1,2,3,4,5,7,10)],flush=True)
torch.set_num_threads(2); np.random.seed(1)
show('theirs: static value + gained',D['se']+gain); show('static value',D['se']); show('full guide',z); show('value after the move (asked)',D['cv'])
for nm,T in {'light':light,'light + gained':{**light,**gn},'theirs as a table':gn,'light + gained + history':{**light,**gn,**hist},'+ place and best':{**light,**gn,**hist,**ctx},'+ victims, zone, SEE, guards':{**light,**gn,**hist,**ctx,**at}}.items(): show(nm,fit(T)[0])
