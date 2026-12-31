import numpy as np,os,sys
sg=lambda x:1/(1+np.exp(-np.clip(x,-40,40)))
def load(p,nmax=1100000):
    f=np.fromfile(os.path.expanduser(p),np.uint8).reshape(-1,32)[:nmax]
    occ=f[:,:8].copy().view('<u8')[:,0]; sc=f[:,24:26].copy().view('<i2')[:,0].astype(float); res=f[:,26]/2.
    nib=np.empty((len(f),32),np.uint8); nib[:,0::2]=f[:,8:24]&15; nib[:,1::2]=f[:,8:24]>>4
    bits=np.unpackbits(f[:,:8],axis=1,bitorder='little'); pc=bits.sum(1).astype(int)
    val=np.arange(32)[None]<pc[:,None]; C=np.stack([((nib==k)&val).sum(1) for k in (0,1,2,3,4,8,9,10,11,12)],1)   # P N B R Q p n b r q
    # bishops' square colours
    sq=np.argsort(~bits.astype(bool),axis=1,kind='stable')[:,:32]; col=((sq>>3)+(sq&7))&1
    wb=[((nib==2)&val&(col==c)).sum(1) for c in(0,1)]; bb=[((nib==10)&val&(col==c)).sum(1) for c in(0,1)]
    ocb=((C[:,2]==1)&(C[:,7]==1)&((wb[0]>0)!=(bb[0]>0))).astype(float)
    return sc,res,pc,C,ocb,f
def feats(sc,pc,C,ocb):
    # symmetrical: everything antisymmetric in White/Black, times functions of the score too
    l=np.clip(sc,-1500,1500)/400; d=(C[:,:5]-C[:,5:]).astype(float); ph=(pc-18)/8.; q=((C[:,4]+C[:,9])>0)*1.
    base=[l,l*abs(l),l**3,np.tanh(l),np.tanh(2*l),np.tanh(4*l)]
    ex=[b*ph for b in base[:5]]+[b*ph*ph for b in base[:5]]+[b*q for b in base[:5]]+[b*ocb for b in base[:5]]+[d[:,i] for i in range(5)]+[d[:,i]*ph for i in range(5)]+[np.tanh(2*l)*(C[:,0]+C[:,5]-10)/4.]+[np.tanh(2*l)*(C[:,3]+C[:,8]-2)]
    return np.stack(base,1),np.stack(base+ex,1)
def cv(X,y,g,lam=50.):
    X=(X)/X.std(0); fold=(g*7919)%10; o=np.zeros(len(y))
    for k in range(10):
        t=fold==k; A=X[~t]; o[t]=X[t]@np.linalg.solve(A.T@A+lam*np.eye(X.shape[1]),A.T@(y[~t]-.5))
    return o+.5
if __name__=='__main__':
    for p in sys.argv[1:]:
        sc,res,pc,C,ocb,f=load(p); nb=np.r_[True,(pc[1:]>pc[:-1])|(res[1:]!=res[:-1])]; game=np.cumsum(nb)-1; blk=game//5
        a,b=feats(sc,pc,C,ocb); y=res; pa,pb=cv(a,y,blk),cv(b,y,blk); ea,eb=(pa-y)**2,(pb-y)**2
        G=blk.max()+1; ga,gb=np.bincount(blk,ea),np.bincount(blk,eb); W=np.random.default_rng(0).multinomial(G,np.ones(G)/G,500); z=100*(1-(W@gb)/(W@ga))
        raw=((sg(sc/400*1.0)-y)**2).mean()
        print(os.path.basename(p),len(y),'games~',game[-1]+1,f'raw {raw:.5f} calibrated by score {ea.mean():.5f}; board features take off {100*(1-eb.mean()/ea.mean()):.2f}% [{np.percentile(z,2.5):.2f}, {np.percentile(z,97.5):.2f}]; rms shift {np.sqrt(((pa-pb)**2).mean()):.4f}; label score vs calibrated rms {np.sqrt(((sg(sc/400)-pa)**2).mean()):.4f}; draws {np.mean(res==.5):.2f}')
        big=np.linalg.norm(C[:,:5].astype(int)-C[:,5:].astype(int),axis=1)
        for nm,m in (('pieces<=10',pc<=10),('11-17',(pc>10)&(pc<18)),('18-24',(pc>17)&(pc<25)),('25+',pc>24),('opp bishops',ocb>0),('no queens',(C[:,4]+C[:,9])==0)):
            print(f'   {nm:12s} {m.mean():.2f}  score-only err {ea[m].mean():.4f} features take off {100*(1-eb[m].mean()/ea[m].mean()):+.2f}%')
