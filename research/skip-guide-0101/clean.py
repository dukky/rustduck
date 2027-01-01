# clean.py FILES : the gate formula of keep-survivor-0101 (caaf166b) against the light tables, with and without the exchange test; held-out games, depth 1 to 3
import sys; src=open('gate.py').read(); i_=src.index("torch.set_num_threads(2); np.random.seed(1)"); exec(src[:i_]); torch.set_num_threads(2); np.random.seed(1)
x=b(D['se']+gain,[-300,-200,-140,-100,-70,-45,-25,-10,0,10,20,30,45,60,80,110,150,220]); c=i('kind')+2*i('imp'); h=te&(D['n_depth']<=3); N_=h.sum(); R_=ok[te].sum(); good=D['see']>=0
core=dict(dm=(d*18+m,162),c=(c,4),kto=(k*64+i('to'),384),kft=((k*4+f3)*4+t3,96),dx=(d*19+x,171)); lt=fit(core)[0]; ls=fit({**core,'kv':at['kv']})[0]
clean=D['se']+gain.clip(-150,300)/2+72*(i('fl')==3)+56*(i('vic')>0)
def line(nm,v,g):
    r=np.nonzero(h)[0]; v=np.where(g,v,-1e9)[r]; o=r[np.argsort(-v,kind='stable')]; a,f_=np.cumsum(ok[o]),np.cumsum(false[o]); tot=len(te[te]); j=lambda q:int(q/100*tot); sh=lambda p:np.searchsorted(a,p/100*R_)/tot*100
    print(f'{nm:34}',*[f'{q}%: {a[j(q)]/R_*100:3.0f} f{f_[j(q)]/a[j(q)]:.2f}' for q in(1,2,3,4,5,7)],'| share asked for 34, 42, 50, 60% kept:',*[f'{sh(p):.2f}' if a[-1]>=p/100*R_ else '-' for p in(34,42,50,60)],flush=True)
A_=np.ones(len(te),bool); p=(clean>10)&good&h; print(f'clean form as set (+10): passes {p.sum()/te.sum()*100:.2f}% keeps {ok[p].sum()/R_*100:.0f}% false per right {false[p].sum()/ok[p].sum():.2f}')
line('old: static + gained',D['se']+gain,A_); line('clean formula',clean,A_); line('clean formula, exchange',clean,good); line('light tables',lt,A_); line('light tables, exchange',lt,good); line('light + victims, exchange',ls,good)
