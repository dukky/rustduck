# forms.py : what each group of facts can tell (boosted trees as the bound), split by game; harm against nodes, weighted by the nodes at stake
import sys,pickle,warnings; from ld import *; warnings.filterwarnings('ignore')
from sklearn.ensemble import HistGradientBoostingClassifier as G
from sklearn.metrics import roc_auc_score as auc, log_loss as ll
def view(name):
    m,i,h,g,n=load(name)
    nn=np.bincount(i,m[:,M['nodes']],minlength=len(h))+1; cnt=np.bincount(i,minlength=len(h)); ok=(h[:,N['pv']]==0)&(cnt>0); dd=np.minimum(h[:,N['depth']],14)
    W=np.array([nn[ok&(dd==d)].mean() if (ok&(dd==d)).any() else 0 for d in range(15)])
    for d in range(2,15): W[d]=max(W[d],W[d-1])
    a=np.arange(len(i)); o=np.argsort(i,kind='stable'); io=i[o]; pos=np.empty(len(i),int); pos[o]=a-np.maximum.accumulate(np.where(np.r_[True,io[1:]!=io[:-1]],a,0)) # rows of inner nodes lie between
    s=(h[i,N['pv']]==0)&(m[:,M['chk_in']]==0)&(m[:,M['idx']]>0)&(m[:,M['cls']]>0)&(m[:,M['best']]>-20000)
    m=m[s]; i=i[s]; D={k:m[:,M[k]].astype(np.float32) for k in MC[2:] if k not in('mv','ctb','nodes','v1' if LIGHT else '')}
    D.update({'n_'+k:h[i,N[k]].astype(np.float32) for k in NC if k in('depth','tts','ttb','se2','n','hang','hmc')}); D['pos']=pos[s].astype(np.float32); D['game']=g[h[i,N['root']]-1].astype(np.int16); D['node']=i.astype(np.int32)
    raw=(h[i,N['raw']].astype(np.float32)-h[i,N['alpha']]); se=np.where(h[i,N['se']]<=-32000,raw,D['se']); D['dv']=D['v0']-raw; D['cv']=se+D['dv']
    if 'v1' in D: D['cq']=se+D['v1']-raw
    return D,W
import os; LIGHT=bool(os.environ.get('LIGHT'))
T=['n_depth','idx','cls','se','kind']
A=T+['qh','qc','cap','imp','ttpv','ttd','chk','men']
F=A+['see','pos','r','best','pk','fl','tl','vic','zone','dto','dd','pawn','left','oth','ans','first','rk','to','frm','n_tts','n_ttb','n_se2','n_n','n_hang','n_hmc']
C=F+['ctd','cts','cse']
V=F+['v0','dv','cv']; Q=V+['v1','cq']
FORMS=dict(T=T,A=A,F=F,C=C,V=V,Q=Q)
def X(D,cols):
    x=np.stack([D[k] for k in cols],1)
    return x
COST=['n_depth','pos','cls','r','se']
def node_harm(D,z,W):
    # a node is lost when every move that matters was skipped: only the best-marked one counts
    t=D['truth']>0; n=D['node'][t]; o=np.lexsort((-z[t],n)); n=n[o]; f=np.r_[True,n[1:]!=n[:-1]]
    return z[t][o][f],W[np.minimum(D['n_depth'][t][o][f],14).astype(int)]
def curve(D,z,W,cost):
    # z: higher = keep. cost of moves kept, harm of nodes lost, as functions of the threshold
    o=np.argsort(-z); cz=z[o]; cc=np.cumsum(cost[o]); hz,hw=node_harm(D,z,W); p=np.argsort(-hz); hz,hw=hz[p],np.cumsum(hw[p])
    k=np.searchsorted(-hz,-cz,'right'); return cc,hw[-1]-np.r_[0,hw][k]
def main_point(D,W,cost):
    z=(D['code']==0).astype(float); hz,hw=node_harm(D,z,W); return cost[z>0].sum(),hw[hz==0].sum()
def report(name,D,z,chat,W,rows=None):
    z=z+(rows if rows is not None else np.log(W[np.minimum(D['n_depth'],14).astype(int)])-np.log(chat)); cost=D['cost'].clip(1,3000)
    c0,h0=main_point(D,W,cost); tot=cost.sum(); cc,hh=curve(D,z,W,cost)
    a=np.searchsorted(cc,c0); b=np.searchsorted(-hh,-h0)
    print(f'   {name:6} harm at main\'s nodes {hh[min(a,len(hh)-1)]/h0:.3f}   nodes at main\'s harm {cc[min(b,len(cc)-1)]/c0:.3f}   (main keeps {c0/tot:.2f} of the cost)',flush=True)
if __name__=='__main__':
    tr=[view(x) for x in sys.argv[1].split(',')]; W=tr[0][1]; D={k:np.concatenate([d[0][k] for d in tr]) for k in tr[0][0]}
    print('W',W.round(1)); sets={x:view(x) for x in sys.argv[2].split(',')}
    R=np.random.RandomState(1); mod={}; te=D['game']%5==0; t=~te&(R.rand(len(te))<float(sys.argv[3]))
    from sklearn.ensemble import HistGradientBoostingRegressor as GR
    cm=GR(loss='poisson',max_leaf_nodes=31,max_iter=60).fit(X(D,COST)[t],D['cost'][t].clip(1,3000)); mod['cost']=cm
    print('train',t.sum(),'matter',D['truth'][t].mean())
    for f,cols in FORMS.items(): mod[f]=G(max_leaf_nodes=63,max_iter=250,learning_rate=.08,l2_regularization=5,min_samples_leaf=200,early_stopping=True,validation_fraction=.1,random_state=1).fit(X(D,cols)[t],D['truth'][t])
    pickle.dump((mod,W),open('mod.pkl','wb'))
    for nm,(E,_) in {'held':({k:v[te] for k,v in D.items()},W),**{x:({k:v[E['game']%5==0] for k,v in E.items()},w) for x,(E,w) in sets.items()}}.items():
        chat=np.maximum(cm.predict(X(E,COST)),.5)
        for lo,hi in((1,99),(3,99),(5,99)):
            s=(E['n_depth']>=lo)&(E['n_depth']<=hi); Z={k:v[s] for k,v in E.items()}
            print(nm,f'depth {lo}+ rows',s.sum(),'matter',round(float(Z['truth'].mean()),4),'games',len(set(Z['game'])))
            for f,cols in FORMS.items():
                p=mod[f].predict_proba(X(Z,cols))[:,1].clip(1e-7,1-1e-7); z=np.log(p/(1-p))
                w=W[np.minimum(Z['n_depth'],14).astype(int)]
                print(f'   {f} auc {auc(Z["truth"],p):.4f} weighted {auc(Z["truth"],p,sample_weight=w):.4f} loss {ll(Z["truth"],p):.4f}',end=' '); report('',Z,z,chat[s],W)
