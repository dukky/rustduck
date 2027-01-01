# rescue.py : among the quiets that main prunes (L move count, F futility, S exchange) at depth 1-3, how well does each sign find those that matter? precision at 23% and 50% found
import sys; from forms import *; import add, head_marks as hm
D,W=view(sys.argv[1]); z,wo=hm.marks(D); te=D['game']%5==0 if len(sys.argv)<3 else np.ones(len(z),bool)
sg={'history':D['qh']+D['qc'],'static value, exchange':D['se']+np.minimum(D['see'],0),'plain formula':hm.marks(D,'plain.txt')[0],'full guide':z,'value after the move':D['cv'],'quiescence after it':D['cq'],'guide + value':z+np.clip(D['cv'],-400,200)/60,'guide + quiescence':z+np.clip(D['cq'],-400,200)/60}
for nm,c,lo,hi in(('L',1,2,3),('L',1,1,1),('F',2,1,3),('S',3,1,8)):
    s=te&(D['code']==c)&(D['n_depth']>=lo)&(D['n_depth']<=hi)&(D['chk']==0); t=D['truth'][s]>0
    print(nm,f'depth {lo}-{hi}: {s.sum()} pruned, {t.mean()*100:.2f}% matter')
    for k,v in sg.items():
        o=np.argsort(-v[s],kind='stable'); c_=np.cumsum(t[o]); r=[]
        for q in(.1,.23,.5): j=np.searchsorted(c_,q*t.sum()); r.append(f'{c_[j]/(j+1)*100:5.1f}%')
        print(f'   {k:24} auc {auc(t,v[s]):.3f} right at 10/23/50% found: '+' '.join(r))
