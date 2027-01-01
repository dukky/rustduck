# lateemit.py FILES OUT.rs : the late-move skip as four small tables, fitted and written as Rust
import sys; out_=sys.argv[2]; sys.argv=sys.argv[:2]
src=open('lightskip.py').read(); exec(src[:src.index("if __name__")])
T={a:base[a] for a in ('dmK','dpc','kft','tt')}; v,w_,c0,o=fit(T); show('four, with the worth table',v+wo); show('four',v); show('four, log of the cost',v-np.log(np.maximum(c,1))*0)
I={q:np.round(w_[a:a+n]*64).astype(int) for (q,(_,n)),a in zip(T.items(),o)}; sc=round(c0*64)+sum(I[q][T[q][0]] for q in T); show('whole numbers',sc.astype(float)); r=np.nonzero(te)[0]
for cut in (0.03,.05,.1,.15,.2,.3): oo=r[np.argsort(sc[r],kind='stable')]; cc=np.cumsum(c[oo])/c[r].sum(); j=np.searchsorted(cc,cut); print(f'{cut*100:.0f}% of the cost at mark {sc[oo[j]]}, {(j/len(r))*100:.0f}% of the moves')
for q in range(1,9):
    x=te&(d==q); lo=x&(sc<-int(sys.argv[3]) if len(sys.argv)>3 else sc<-400); print('depth',q,f'cost saved there {c[lo].sum()/c[x].sum()*100:.1f}% good lost {(w*G_)[lo].sum()/(w*G_)[x].sum()*100:.2f}%')
with open(out_,'w') as f:
    f.write(f'// Written by research/skip-guide-0101/lateemit.py; do not edit.\npub(super) const BIAS: i32 = {round(c0*64)};\n')
    def arr(nm,a,doc):
        a=np.array(a); ty='i16'
        for n in a.shape[::-1]: ty=f'[{ty}; {n}]'
        g=lambda a:'['+', '.join(g(q) if q.ndim else str(int(q)) for q in a)+']'
        f.write(f'/// {doc}\npub(super) static {nm}: {ty} = {g(a)};\n')
    arr('MARGIN',I['dmK'].reshape(9,13,2),'By depth, static value against alpha, expected cut node.'); arr('PLACE',I['dpc'].reshape(9,12,5),'By depth, place in the list, kind of move.'); arr('STATE',I['kft'].reshape(6,4,4),'By piece, what attacks it before and after: nothing, something, (unused), a lesser piece.'); arr('HASH',I['tt'].reshape(4,8),'By the table entry: its depth against ours, its score against alpha.')
