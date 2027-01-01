# what the extra skips would do: of the moves that main searches, by threshold
from forms import *; from head_marks import marks; sys.argv=['x','hk0']
D,W=view('hk0'); z,wo=marks(D); z=(z+wo)*64; s=(D['code']==0)&(D['chk']==0)&(D['n_depth']<=8); te=D['game']%5==0; s&=te; G=(D['first']>0)&(D['truth']>0); B=(D['first']>0)&(D['n_high']==0); w=W[np.minimum(D['n_depth'],14).astype(int)]; c=D['cost'].clip(1,3000)
print('searched late moves',s.sum(),'cost',c[s].sum(),'of all late',c[te&(D['code']==0)].sum())
for t in(180,200,230,260,300,350):
    p=s&(z<-t); print(t,f'skips {p.sum()/s.sum()*100:5.1f}% of moves {c[p].sum()/c[s].sum()*100:5.1f}% of cost; loses {(w*G)[p].sum()/(w*G)[s].sum()*100:4.1f}% of the good, {(w*B)[p].sum()/(w*B)[s].sum()*100:4.1f}% of the false; good lost per 1000 nodes saved {(w*G)[p].sum()/c[p].sum()*1000:.1f} (all searched: {(w*G)[s].sum()/c[s].sum()*1000:.0f})')
