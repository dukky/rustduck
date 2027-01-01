# head.py RANK MODE : a small product head on the net's activations at the node; MODE value = taught the net's value after the move minus before, matter = taught the yes/no on top of the sum of tables
import sys,torch,time; from forms import *; import add
torch.set_num_threads(int(os.environ.get('TH','1'))); torch.manual_seed(1)
Rk=int(sys.argv[1]); mode=sys.argv[2]; EP=int(os.environ.get('EP','3')); AC=os.environ.get('ACT','relu')
def marks(D):
    Z=add.bins(D); L=[l.split() for l in open('full.txt')]; z=np.int32(int(L[0][0]))
    for l in L[1:-1]: z=z+np.array(l[1:],np.int32)[add.idx(Z,l[0].split(',')[:-1])]
    return z/64, np.array(L[-1][1:],int)[((Z['d'].astype(int)*12+Z['p'])*5+Z['c'])*4+Z['E']]/64
def prep(name,keep=1.0):
    D,W=view(name); n=load(name)[4]; z,wo=marks(D); h=np.array(n['h']); brd=n['b']
    w=h[D['node'],N['n']-0*1]*0+h[D['node'],N['white']]
    # own king's side of the board, as the net mirrors it
    kf=np.zeros(len(h),np.int8)
    for a in range(0,len(h),200000):
        b=np.array(brd[a:a+200000]); c=np.where(h[a:a+200000,N['white']]>0,6,12)[:,None]; kf[a:a+200000]=(b==c).argmax(1)%8
    f=(kf[D['node']]>=4)*7; to=D['to'].astype(int)^f; fr=D['frm'].astype(int)^f
    return D,W,n,z,wo,torch.from_numpy(D['pk'].astype(np.int64)*64+to),torch.from_numpy(D['pk'].astype(np.int64)*64+fr),h
class Head(torch.nn.Module):
    def __init__(s):
        super().__init__(); s.a=torch.nn.Linear(1024,Rk); s.e=torch.nn.Embedding(384,Rk+1); s.f=torch.nn.Embedding(384,Rk+1); torch.nn.init.normal_(s.e.weight,0,.1); torch.nn.init.normal_(s.f.weight,0,.1); s.b=torch.nn.Parameter(torch.zeros(1))
    def forward(s,x,ix,to,fr):
        h=s.a(x); h=h.clamp(0,1) if AC=='relu' else h; v=s.e(to)+s.f(fr); return (h[ix]*v[:,:-1]).sum(1)+v[:,-1]+s.b
def batches(D,sel,size,shuffle):
    # rows grouped by node
    r=np.nonzero(sel)[0]; r=r[np.argsort(D['node'][r],kind='stable')]; nd=D['node'][r]; st=np.nonzero(np.r_[True,nd[1:]!=nd[:-1]])[0]; en=np.r_[st[1:],len(r)]; nodes=nd[st]; o=np.arange(len(st))
    blk=[o[i:i+size] for i in range(0,len(o),size)]; 
    if shuffle: np.random.shuffle(blk)
    for b in blk: yield nodes[b],r[st[b[0]]:en[b[-1]]],np.repeat(np.arange(len(b)),en[b]-st[b])
def target(D,h): raw=h[D['node'],N['raw']]-h[D['node'],N['alpha']]; return ((D['v0']-raw).clip(-600,600)/100).astype(np.float32)
D,W,n,z,wo,to,fr,h=prep('a0'); te=D['game']%5==0; net=Head(); ep=EP; nb=len(list(batches(D,~te,512,False))); opt=torch.optim.Adam(net.parameters(),lr=3e-3); sch=torch.optim.lr_scheduler.OneCycleLR(opt,5e-3,total_steps=ep*nb+1,pct_start=.1)
Y=target(D,h) if mode=='value' else D['truth']; ww=(W[np.minimum(D['n_depth'],14).astype(int)]**.5); ww=(ww/ww.mean()).astype(np.float32); zt=torch.from_numpy(z.astype(np.float32)); t0=time.time(); print('rows',len(Y),'nodes',nb*512,flush=True)
def out(net,D,n,to,fr,sel):
    o=np.zeros(len(D['node']),np.float32)
    with torch.no_grad():
        for nd,r,ix in batches(D,sel,2048,False): o[r]=net(torch.from_numpy(np.array(n['x'][nd])).float()/127,torch.from_numpy(ix),to[r],fr[r]).numpy()
    return o
for e in range(ep):
    tot=0
    for nd,r,ix in batches(D,~te,512,True):
        p=net(torch.from_numpy(np.array(n['x'][nd])).float()/127,torch.from_numpy(ix),to[r],fr[r]); y=torch.from_numpy(Y[r])
        l=((p-y)**2).mean() if mode=='value' else (torch.nn.functional.binary_cross_entropy_with_logits(p+zt[r],y,reduction='none')*torch.from_numpy(ww[r])).mean()
        opt.zero_grad(); l.backward(); opt.step(); sch.step(); tot+=l.item()
    print('epoch',e,round(tot/nb,5),round(time.time()-t0),'s',flush=True)
torch.save(net.state_dict(),f'head_{mode}{Rk}.pt'); o=out(net,D,n,to,fr,np.ones(len(te),bool)); np.save(f'head_{mode}{Rk}.npy',o)
if mode=='value': y=Y[te]; print('explained of the change of value',1-((o[te]-y)**2).mean()/y.var(),'mean by piece and squares only',1-((y-y.mean())**2).mean()/y.var())
def show(nm,D,z2,wo,W,sel):
    for lo in(1,3,5):
        s=sel&(D['n_depth']>=lo); Q_={k:v[s] for k,v in D.items()}; p=1/(1+np.exp(-z2[s])); wt=W[np.minimum(Q_['n_depth'],14).astype(int)]
        print(f'{nm} depth {lo}+ auc {auc(Q_["truth"],p):.4f} weighted {auc(Q_["truth"],p,sample_weight=wt):.4f} loss {ll(Q_["truth"],p.clip(1e-7,1-1e-7)):.4f}',end=' '); report('',Q_,z2[s],None,W,wo[s],)
if mode=='matter': show('tables',D,z,wo,W,te); show('+ head',D,z+o,wo,W,te)
else:
    # value after the move as told by the head, joined to the tables by trees on three numbers (the same done with the true value)
    R=np.random.RandomState(1); tr=~te&(R.rand(len(te))<.25); base=target(D,h)
    raw=((h[D['node'],N['raw']]-h[D['node'],N['alpha']])/100).astype(np.float32)
    for nm,a in(('tables + head value',o),('tables + true value',base)):
        cols=lambda s: np.stack([z[s],a[s],a[s]+raw[s],D['n_depth'][s]],1)
        g=G(max_leaf_nodes=31,max_iter=150,learning_rate=.08,min_samples_leaf=300).fit(cols(tr),D['truth'][tr]); p=g.predict_proba(cols(te))[:,1].clip(1e-7,1-1e-7); z2=np.zeros(len(te)); z2[te]=np.log(p/(1-p)); show(nm,D,z2,wo,W,te)
