# lightfit.py FILES OUT.rs : the light gate, fitted and written as Rust
import sys; out=sys.argv[2]; src=open('gate.py').read(); i=src.index("torch.set_num_threads(2); np.random.seed(1)"); exec(src[:i]); torch.set_num_threads(2); np.random.seed(1)
XE=[-300,-200,-140,-100,-70,-45,-25,-10,0,10,20,30,45,60,80,110,150,220]; GE=[-60,-30,-15,-5,5,10,20,30,45,65,90,130,200]
x=b(D['se']+gain,XE); gb=b(gain,GE); c=i('kind')+2*i('imp')
core=dict(dm=(d*18+m,162),c=(c,4),kto=(k*64+i('to'),384),kft=((k*4+f3)*4+t3,96),dx=(d*19+x,171))  # squares left and the gain by piece added nothing
theirs=D['se']+gain; r=te
for mg in(0,15,30): p=theirs[r]+mg>0; print('theirs, margin',mg,f'passes {p.mean()*100:.2f}% keeps {ok[r][p].mean()/1 and ok[r][p].sum()/ok[r].sum()*100:.0f}%, false per right {false[r][p].sum()/ok[r][p].sum():.2f}')
show('theirs',theirs); 
for nm,T in dict(core=core,victims={**core,'kv':at['kv'],'kz':at['kz']},victims_see={**core,'kv':at['kv'],'kz':at['kz'],'e':at['e']},all_={**core,**{'kv':at['kv'],'kz':at['kz'],'e':at['e'],'g':at['kft']}}).items():
    v,w_,c0,o=fit(T); show(nm,v)
    if nm=='core': keep=(v,w_,c0,o)
v,w_,c0,o=keep; I={q:np.round(w_[a:a+n]*64).astype(int) for (q,(_,n)),a in zip(core.items(),o)}
lin=lambda e,lo,n: np.searchsorted(np.array(e),lo+5*np.arange(n),'right')
near=np.stack([I['dx'][q*19+lin(XE,-305,107)] for q in range(9)])
score=round(c0*64)+I['dm'][core['dm'][0]]+I['c'][c]+I['kto'][core['kto'][0]]+I['kft'][core['kft'][0]]+near[d,((D['se']+gain).clip(-305,225).astype(int)+305)//5]
show('as whole numbers',score.astype(float)); q_=score[te]
for p in(1.5,2,3,4,5,7): t_=np.quantile(q_,1-p/100); print(f'passes {p}% at {t_:.0f}')
with open(out,'w') as f:
    w=f.write; w('// Written by research/skip-guide-0101/lightfit.py; do not edit.\n'); w(f'pub(super) const BIAS: i32 = {round(c0*64)};\n')
    w(f'/// The most that the piece, its square and its attackers can add.\npub(super) const REST: i32 = {max(I["kto"][q*64:q*64+64].max()+I["kft"][q*16:q*16+16].max() for q in range(6))};\n')
    def arr(nm,a):
        a=np.array(a); ty='i16'
        for n in a.shape[::-1]: ty=f'[{ty}; {n}]'
        def g(a): return '['+', '.join(g(q) if q.ndim else str(int(q)) for q in a)+']'
        w(f'pub(super) static {nm}: {ty} = {g(a)};\n')
    arr('MARGIN',I['dm'].reshape(9,18)); arr('NODE',I['c']); arr('TO',I['kto'].reshape(6,64)); arr('STATE',I['kft'].reshape(6,4,4)); arr('NEAR',near)
    # the first step of NEAR from which a row ever reaches so much: [depth][(needed + 512) / 8], 107 = never
    arr('FIRST',[[next((q for q in range(107) if near[a][q]>=8*n-512),107) for n in range(128)] for a in range(9)])
