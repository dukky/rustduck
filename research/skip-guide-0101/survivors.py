# survivors.py : of the quiets dropped by move count or futility at depth 1-3 (checks left out), what share of the right survivors (quiescence clears alpha and the move matters 2 plies deeper) passes a gate that lets 5, 7, 10% through
from forms import *; from head_marks import marks
D,W=view(sys.argv[1]); z,wo=marks(D); zp=marks(D,'plain.txt')[0]; s=(D['game']%5==0)&((D['code']==1)|(D['code']==2))&(D['n_depth']<=3)&(D['chk']==0)
R_=(D['first'][s]>0) if sys.argv[1][0]=='h' else (D['cq'][s]>0); t=R_&(D['truth'][s]>0); print('confirmed in all',R_.sum(),'pruned',s.sum(),'right survivors',t.sum(),'games',len(set(D['game'][s])))
for k,v in {'static value':D['se'],'history':D['qh']+D['qc'],'plain formula':zp,'full guide':z,'guide, static value again':z+D['se'].clip(-300,100)/60,'value after the move':D['cv']}.items():
    o=np.argsort(-v[s],kind='stable'); c=np.cumsum(t[o]); print(f'{k:26}',*[f'{q}%: {c[int(q/100*len(o))]/t.sum()*100:.0f}% kept' for q in(5,7,10,15,20)])
