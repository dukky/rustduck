import sys; sys.path.insert(0,'wt-lmr/scripts/diag')
from lmr_signals import *
NO=pd.read_csv if 0 else None
def prep(p,arms=False):
    d=load(p,arms)
    noeval=d.se.abs()>31000
    d=d[~noeval & (d.r>0)].copy()          # reduced quiets out of check (all of them have an eval)
    c=lambda x,k=600:x.clip(-k,k)
    d['hi']=(d.f_s>0).astype(int); d['conf']=((d.f_s>0)&(d.f_deep>0)).astype(int)
    d['miss']=((d.f_s>0)&(d.r_s<=0)).astype(int); d['fh']=((d.r_s>0)&(d.f_s<=0)).astype(int); d['rh']=(d.r_s>0).astype(int)
    d['w']=(1000. if p.split('/')[-1][0]=='a' else 1e6/150)/2**(d.depth-3).clip(0,6)
    d['hist']=d.qh+d.ch; d['hpos']=((d.qh>0)|(d.ch>0)).astype(int)
    d['m_static']=c(d.se-d.alpha); d['m_child']=c(d.child-d.alpha); d['m_best']=c(d.best-d.alpha); d['m_first']=c(d['first']-d.alpha)
    d['gain']=c(d.child-d.corr_se,300)
    d['imp_amt']=np.where(d.prior.abs()>31000,0,c(d.se-d.prior)); d['imp_has']=(d.prior.abs()<=31000)*1
    d['opp_worse']=np.where(d.opp_prior.abs()>31000,0,c(d.se+d.opp_prior))
    d['tt_m']=np.where(d.ttb>0,c(d.tts-d.alpha),0); d['tt_dd']=np.where(d.ttb>0,d.ttd-d.depth,-20)
    d['c_m']=np.where(d.cb>0,c(d.cs-d.alpha),0); d['c_dd']=np.where(d.cb>0,d.cd-(d.depth-1),-20)
    d['l_first']=np.log2(1+d.n_first); d['l_late']=np.log2(1+d.n_late/np.maximum(d.sib,1))
    d['corr_sz']=c(d.corr_se-d.raw_se,200); d['frac']=d.idx/d.legal
    return d.reset_index(drop=True)
G={ 'move history (value)':['qh','ch'],'move history (sign, as used)':['hpos'],'cut-node flag':['cut'],'PV node':['pv'],'was on the PV':['ttpv'],
 'improving (flag)':['improving'],'improving (amount)':['imp_amt','imp_has'],'priority class':['exempt'],'gives check':['check'],
 'static eval - alpha':['m_static'],'child eval - alpha':['m_child'],'child eval - own eval':['gain'],'best sibling - alpha':['m_best'],'first move - alpha':['m_first'],
 'siblings needing 2nd reply':['slow','quick','sib'],'sibling re-searches':['research'],'nodes per late sibling':['l_late','l_first'],
 'hash move and entry':['ttkind','ttb','tt_m','tt_dd'],'child table entry':['cb','c_m','c_dd','cm'],
 'best reply history':['reply_hist'],'ready reply (counter, killer)':['counter','killer'],'number of replies':['replies'],
 'piece attacked / target attacked':['from_att','to_att','from_lesser','to_lesser'],'exchange value':['see'],'moving piece':['mover'],
 'own reduction at parent':['parent_r'],'opponent eval change':['opp_worse'],'move before (null, capture)':['prev_tact','null_parent'],
 'alpha raised':['raised'],'legal moves, share seen':['legal','frac'],'material, clock':['men','clock'],'correction size':['corr_sz'],'ply':['ply']}
