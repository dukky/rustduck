# bound.py : trees over the free facts against the sum of tables on the same games; then which facts carry it
from forms import *; from head_marks import marks
from sklearn.ensemble import HistGradientBoostingClassifier as G
D,W=view('a0'); te=D['game']%5==0; z,wo=marks(D); R=np.random.RandomState(1); tr=~te&(R.rand(len(te))<float(os.environ.get('FR','.5')))
def show(nm,z2):
    for lo in(1,3):
        s=te&(D['n_depth']>=lo); Q_={k:v[s] for k,v in D.items()}; print(f'{nm:28} {lo}+ auc {auc(Q_["truth"],z2[s]):.4f}',end=' '); report('',Q_,z2[s],None,W,wo[s])
def fit(nm,cols,it=300,lf=63,inter=None):
    g=G(max_leaf_nodes=lf,max_iter=it,learning_rate=.08,l2_regularization=5,min_samples_leaf=200,interaction_cst=inter,random_state=1).fit(X(D,cols)[tr],D['truth'][tr]); p=g.predict_proba(X(D,cols)[te])[:,1].clip(1e-7,1-1e-7); z2=np.zeros(len(te)); z2[te]=np.log(p/(1-p)); show(nm,z2)
show('tables',z); fit('trees, all free facts',F)
for nm,o in dict(reply=['ans','rk','first'],attack=['fl','tl','vic','zone','left','oth','n_hang'],see=['see'],hash=['ttd','n_tts','n_ttb'],squares=['to','frm','dto','dd','pawn'],best=['best'],hist=['qh','qc','cap'],n=['n_n','n_se2','n_hmc','men','imp']).items(): fit('without '+nm,[c for c in F if c not in o],150)
fit('with the child from the hash',C)
