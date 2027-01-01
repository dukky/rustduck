# add.py TRAIN TESTS FRAC OUT : the cheap form, a sum of small tables in 1/64 nat, fitted as log odds; prints accuracy beside the trees' sets; LEAVE=term,... leaves terms out
import sys,os,torch; from forms import *
torch.manual_seed(1); torch.set_num_threads(int(os.environ.get('TH','1')))
def b(x,e): return np.searchsorted(np.array(e),x,'right').astype(np.int16)
DE=[1,2,3,4,5,6,8,11]; PE=[1,2,3,4,6,8,10,13,17,22,30]; SE=[-700,-400,-250,-160,-100,-60,-30,0,30,70,130,250]; EE=[-800,-450,-300,-200,-90,-1,0,1,100,300]; HE=[-8000,-4000,-2000,-1000,-400,-100,0,1,300,1000,2500,5000,9000]; RE=[-600,-350,-200,-120,-60,-25,-8]
SIZE=dict(d=9,p=12,c=5,s=13,E=4,e=11,h=14,q=14,k=6,K=2,f=4,t=4,v=6,z=6,a=7,x=3,l=3,o=4,w=16,i=2,y=2,g=2,T=4,S=8,D=8,B=8,m=2,to=64,fr=64,u=9,n=3)
def bins(D):
    i=lambda k,o=0:(D[k]+o).astype(np.int64)
    return dict(E=b(D['se'],[-250,-60,30]),d=b(D['n_depth'],DE),p=b(D['pos'],PE),c=i('cls',-1),s=b(D['se'],SE),e=b(D['see'],EE),h=b(D['qh'],HE),q=b(D['qc'],HE),k=i('pk'),K=i('kind'),f=i('fl'),t=i('tl'),v=i('vic'),z=i('zone',2),a=i('ans',1),x=i('rk'),l=i('left'),o=i('oth'),w=i('pawn').clip(0,15),
        i=i('imp'),y=i('ttpv'),g=i('chk'),T=b(D['ttd']-D['n_depth'],[-90,-3,0])*(D['ttd']>=0),S=b(np.where(D['ttd']>=0,D['n_tts'],0),[-150,-60,-20,0,20,60,150]),D=i('dto').clip(0,7),B=b(D['best'],RE),m=(D['men']<16).astype(np.int64),to=i('to'),fr=i('frm'),u=b(D['cap'],[-8000,-3000,-800,0,1,800,3000,8000]),n=b(D['n_hang'],[1,2]))
TERMS='dpc dsK dec de0se hdc qdc kft kvg kz ax lo kw iyd TS kD dB kto kfr cud sm nsK gde'.split(); TERMS[3]='se'
TERMS=os.environ.get('TERMS',' '.join(TERMS)).split()
if os.environ.get('PLAIN'): TERMS='dpc dsK dec hdc qdc iyd cud gde se sm'.split()
def idx(Z,t,tab=None):
    r=np.int32(0)
    for ch in t: r=r*SIZE[ch]+Z[ch].clip(0,SIZE[ch]-1).astype(np.int32)
    return r
def sz(t): return int(np.prod([SIZE[ch] for ch in t]))
def parse(t):  # two-letter names to, fr
    o=[]; 
    while t: n=2 if t[:2] in('to','fr') else 1; o.append(t[:n]); t=t[n:]
    return o
if __name__=='__main__':
    tr=[view(x) for x in sys.argv[1].split(',')]; W=tr[0][1]; D={k:np.concatenate([d[0].pop(k) for d in tr]) for k in list(tr[0][0])}; del tr
    leave=os.environ.get('LEAVE','').split(','); terms=[parse(t) for t in TERMS if t not in leave]
    Z={k:v.astype(np.int16) for k,v in bins(D).items()}; offs=np.cumsum([0]+[sz(t) for t in terms]); ix=np.stack([idx(Z,t)+o for t,o in zip(terms,offs)],1).astype(np.int32); print('terms',len(terms),'cells',offs[-1],flush=True)
    te=D['game']%5==0; R=np.random.RandomState(1); t=np.nonzero(~te&(R.rand(len(te))<float(sys.argv[3])))[0]
    I=torch.from_numpy(ix[t]); TG=os.environ.get('TARGET'); K=float(os.environ.get('KAPPA','0')); y_=D['truth'] if not TG else ((D['first']>0)&(D['truth']>0)).astype(np.float32); bad=(D['first']>0)&(D['n_high']==0); Y=torch.from_numpy(y_[t]); ww=torch.from_numpy((W[np.minimum(D['n_depth'][t],14).astype(int)]**.5).astype(np.float32)); ww=ww*torch.from_numpy(1+K*bad[t].astype(np.float32)); ww/=ww.mean()
    E=torch.nn.Embedding(int(offs[-1]),1); torch.nn.init.zeros_(E.weight); bias=torch.nn.Parameter(torch.tensor(-4.)); opt=torch.optim.Adam([E.weight,bias],lr=.02)
    n=len(I); B=8192; ep=int(os.environ.get('EP','6')); st=ep*(n//B); sch=torch.optim.lr_scheduler.OneCycleLR(opt,.03,total_steps=st,pct_start=.1)
    for e in range(ep):
        p=torch.randperm(n); tot=0
        for j in range(n//B):
            s=p[j*B:(j+1)*B]; o=E(I[s].long()).sum((1,2))+bias; l=(torch.nn.functional.binary_cross_entropy_with_logits(o,Y[s],reduction='none')*ww[s]).mean()+2e-7*(E.weight**2).sum(); opt.zero_grad(); l.backward(); opt.step(); sch.step(); tot+=l.item()
        print('epoch',e,round(tot/(n//B),5),flush=True)
    w=np.round(E.weight.detach().numpy()[:,0]*64).clip(-32000,32000).astype(np.int16); b0=round(float(bias)*64)
    c_=D['cost'][~te].clip(1,3000); ci=((Z['d'].astype(int)*12+Z['p'])*5+Z['c'])*4+Z['E']; ci=ci[~te]; Zd=Z['d'][~te];  # training games only
    num=np.bincount(ci,c_,2160); den=np.bincount(ci,minlength=2160); up=np.bincount(ci//20*20,c_,2160)[np.arange(2160)//20*20]/np.maximum(1,np.bincount(ci//20*20,minlength=2160)[np.arange(2160)//20*20]); dm=np.bincount(Zd,c_,9)/np.maximum(1,np.bincount(Zd,minlength=9))
    up=np.where(up>0,up,dm[np.arange(2160)//240]).clip(1); ch=(num+30*up)/(den+30); Wd=np.array([W[1],W[1],W[2],W[3],W[4],W[5],W[6],W[8],W[11]]); worth=np.round(64*(np.log(Wd[np.arange(2160)//240])-np.log(ch.clip(1)))).astype(int)
    with open(sys.argv[4],'w') as f: f.write(f'{b0}\n'+''.join(''.join(f'{x},' for x in t)+' '+' '.join(map(str,w[a:b_]))+'\n' for t,a,b_ in zip(terms,offs,offs[1:])))
    open(sys.argv[4],'a').write('worth '+' '.join(map(str,worth))+'\n')
    for nm in ['held']+[x for x in sys.argv[2].split(',') if x]:
        G_={k:v[te] for k,v in D.items()} if nm=='held' else view(nm)[0]
        if nm!='held': q=G_['game']%5==0; G_={k:v[q] for k,v in G_.items()}
        Zt=bins(G_); z=(b0+sum(w[idx(Zt,t_)+o].astype(int) for t_,o in zip(terms,offs)))/64; wo=worth[((Zt['d']*12+Zt['p'])*5+Zt['c'])*4+Zt['E']]
        for lo in(1,3,5):
            s=G_['n_depth']>=lo; Q_={k:v[s] for k,v in G_.items()}; zz=z[s]; p=1/(1+np.exp(-zz)); wt=W[np.minimum(Q_['n_depth'],14).astype(int)]
            print(f'{nm} depth {lo}+ ADD auc {auc(Q_["truth"],p):.4f} weighted {auc(Q_["truth"],p,sample_weight=wt):.4f} loss {ll(Q_["truth"],p.clip(1e-7,1-1e-7)):.4f}',end=' '); report('',Q_,zz,None,W,wo[s]/64)
            print('     ',end=' '); report2(Q_,zz+wo[s]/64,W)
            zw=np.sort(zz+wo[s]/64)[::-1]; cst=Q_['cost'].clip(1,3000); oo=np.argsort(-(zz+wo[s]/64)); cc=np.cumsum(cst[oo]); print('      equal nodes at worth',round(float(zw[min(len(zw)-1,np.searchsorted(cc,main_point(Q_,W,cst)[0]))]*64)))
