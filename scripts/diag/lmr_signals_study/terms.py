from feat import *
from sklearn.linear_model import LogisticRegression
import sys
p=sys.argv[1]; d=prep(p); W=d.w
print(p,'rows',len(d),'games',d.game.nunique(),'events hi',d.hi.sum(),'miss',d.miss.sum(),'conf',d.conf.sum())
wm=lambda x,m=None:np.average(x if m is None else x[m],weights=W if m is None else W[m])
print('weighted: P(hi) %.4f P(miss) %.4f conf|hi %.2f P(red high) %.4f false high %.4f'%(wm(d.hi),wm(d.miss),wm(d.conf,d.hi==1),wm(d.rh),wm(d.fh)))
print('nodes: full %.1f reduced %.1f'%(wm(d.f_n),wm(d.r_n)))
for nm,ww in (('per move',W),('per saved node',W*(d.f_n-d.r_n).clip(0))):
    print(nm,'depth share',(ww.groupby(d.depth).sum()/ww.sum()).round(3).to_dict())
# concentration
for lo,hi in ((3,5),(6,8),(9,30)):
    e=d[(d.depth>=lo)&(d.depth<=hi)]; s=(e.f_n-e.r_n)*e.w; print('depth',lo,hi,'same nodes %.2f'%np.average(e.f_n<=e.r_n,weights=e.w),'f_n==1 %.2f'%np.average(e.f_n==1,weights=e.w), 'share of saving from top 1%%/5%%/10%% of moves:',[round(s.sort_values(ascending=False).iloc[:int(len(s)*q)].sum()/s.sum(),2) for q in (.01,.05,.1)])
# does each term change whole-ply r?
T=dict(cut=('cut',lambda e:np.where(e.cut==1,2048 if 0 else CUT,0)),)if 0 else None
def whole(raw,dep): return np.clip((raw+512)//1024,0,dep-2)
import re
src=open('wt-lmr/src/main.rs').read()+open('wt-lmr/src/uci.rs').read()+open('wt-lmr/src/search.rs').read()
print(re.findall(r'lmr_cut_node_1024: ?-?\d+',src))
CUT=int(re.findall(r'lmr_cut_node_1024: ?(\d+)',src)[0])
extra=((d.depth>=5)&(d.idx>=7)).astype(int)
near=((d.check==0)&(d.child>d.alpha-13)).astype(int)
ttp=((d.ttpv==1)&(d.pv==0)).astype(int); hs=((d.hpos==1)|(d.exempt==1)).astype(int)
terms={'cut':(d.cut,CUT),'extra':(extra,1143),'check':(d.check,-963),'history':(d.hpos*(d.exempt==0),-1040),'priority':(d.exempt,-1040),'waspv':(ttp,-1024),'notimp':(1-d.improving,304),'near':(near,-1056)}
assert (whole(d.raw,d.depth)==d.r).all()
# fit
X=[]
cols=[]
for v in range(3,13): X.append((d.depth.clip(3,12)==v)*1.); cols.append('d%d'%v)
lm=np.log(d.idx); X+= [lm,lm**2, lm*np.log(d.depth)]; cols+=['lm','lm2','lmd']
for k,(f,_) in terms.items(): X.append(f*1.); cols.append(k)
X.append(d.pv*1.);cols.append('pv')
X=np.array(X).T
def fit(y,m):
    b=[]
    g=d.game[m].values; u=np.unique(g); 
    keep=(y[m]==1)|(np.random.default_rng(2).random(m.sum())<0.1); XX=X[m][keep]; yy=y[m][keep]; sw=np.where(yy==1,1,10.); gg=g[keep]
    f=lambda s:LogisticRegression(C=100,max_iter=400,fit_intercept=False).fit(XX[s],yy[s],sample_weight=sw[s]).coef_[0]
    full=f(np.ones(len(yy),bool)); parts=np.array_split(np.random.default_rng(3).permutation(u),12)
    jk=np.array([f(~np.isin(gg,q)) for q in parts]); se=np.sqrt(11/12*((jk-jk.mean(0))**2).sum(0)); return full,se
allm=np.ones(len(d),bool); low=(d.rh==0).values
a,sa=fit(d.hi.values,allm); b,sb=fit(d.miss.values,low)
print('term   plies  share_true  changes_r  by1ply | logodds(full high)  logodds(miss|low) | saving ratio')
for k,(f,t) in terms.items():
    i=cols.index(k); on=f==1
    ch=(whole(d.raw-f*t,d.depth)!=d.r)
    print('%-9s %+.2f %.3f %.3f (d3-5 %.2f d6-8 %.2f d9+ %.2f of its uses) | %+.2f+-%.2f  %+.2f+-%.2f | mean f_n on %.1f off %.1f'%(k,t/1024,np.average(on,weights=W),np.average(ch,weights=W),*[np.average(ch[on&m],weights=W[on&m]) for m in (d.depth<6,(d.depth>5)&(d.depth<9),d.depth>8)],a[i],sa[i],b[i],sb[i],np.average(d.f_n[on],weights=1/W[on]*0+1),d.f_n[~on].mean()))
print('pv',a[cols.index('pv')],sa[cols.index('pv')],b[cols.index('pv')])
