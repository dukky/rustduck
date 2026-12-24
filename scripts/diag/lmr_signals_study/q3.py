from final import *
import subprocess
s=Set('data3/a'); d=s.d; wt=s.wt; hi=s.hi; i=s.i
M=sum(int(subprocess.run(['grep','-c','^M',f],capture_output=True,text=True).stdout) for f in glob.glob('data3/a.*.[wb]'))
print('searches',M,'events',hi.sum())
r=d.r.values.astype(int); n=s.NN[i,r]/wt; miss=hi&(s.S[i,r]<=0); fh=(~hi)&(s.S[i,r]>0); found=hi&~miss
per=wt/M
nred=np.where(True,s.N[i,r],0); nful=s.N[:,0]; nmax=s.N[i,s.cap]
print('per 100k-node search: reduced quiets %.0f; would beat alpha %.1f, found %.1f, missed %.1f, false alarms %.1f'%(per.sum(),(per*hi).sum(),(per*found).sum(),(per*miss).sum(),(per*fh).sum()))
print(' nodes in reduced searches (nested ones counted again) %.0f; re-searches of found %.0f; of false alarms %.0f; at full depth instead %.0f; at the most reduction %.0f'%((per*nred).sum(),(per*nful*found).sum(),(per*nful*fh).sum(),(per*nful).sum(),(per*nmax).sum()))
low=~hi
over=(nred-nmax)*low; print(' nodes above the most reduction, on moves that fail low anyway: %.0f, share on top 5%% of moves %.2f'%((per*over).sum(),0))
same=(nful<=nred); print(' decision without effect on nodes or outcome (full costs the same): %.2f; same nodes at every reduction: %.2f'%(np.average(same,weights=wt),np.average(np.nanmax(np.where(np.arange(12)<=s.cap[:,None],s.N,np.nan),1)==np.nanmin(np.where(np.arange(12)<=s.cap[:,None],s.N,np.nan),1),weights=wt)))
o=np.argsort(-over*1.0); cw=np.cumsum(wt[o])/wt.sum(); co=np.cumsum((over*wt)[o])/(over*wt).sum(); print(' share of that waste on the worst 1/5/10%% of moves: %.2f %.2f %.2f'%tuple(co[np.searchsorted(cw,q)] for q in (.01,.05,.1)))
g=d.child-d.raw_se
F={'child eval >= alpha-13':(d.child>d.alpha-13),'child >= alpha':(d.child>=d.alpha),'child < alpha-150':(d.child<d.alpha-150),'static >= alpha':(d.se>=d.alpha),'PV':d.pv==1,'cut':d.cut==1,'expected all node':(d.pv==0)&(d.cut==0),'improving':d.improving==1,'check':d.check==1,'history > 0':(d.hpos==1),'killer/counter':d.exempt==1,'loses material (SEE<0)':d.see<3,'capture-hash move':d.ttkind==2,'no hash move':d.ttkind==0,'earlier sibling needed 2nd reply':d.slow>0,'move 3-5':d.idx<6,'move 6-15':(d.idx>5)&(d.idx<16),'move 16+':d.idx>15,'depth 3-5':d.depth<6,'depth 6-8':(d.depth>5)&(d.depth<9),'depth 9+':d.depth>8,'reduction at cap':d.r==d.depth-2}
print('%-32s %6s %6s %6s %6s %8s %9s'%('share of','moves','missed','found','waste','P(high)%','miss|high'))
A=lambda m,w:(w*m).sum()/w.sum()
for k,v in F.items():
    v=np.asarray(v); print('%-32s %6.2f %6.2f %6.2f %6.2f %8.2f %9.2f'%(k,A(v,wt),A(v,wt*miss),A(v,wt*found),A(v,wt*over),100*A(hi,wt*v),A(miss,wt*(v&hi))))
print('median missed: depth %.0f move %.0f r %.0f child-alpha %.0f'%tuple(np.median(x[miss]) for x in (d.depth,d.idx,d.r,d.child-d.alpha)))
# history at like depth and move number
p=pd.concat([prep('data/a'),prep('data2/a')]); X=basef=None
from fit2 import basef
B=basef(p); rng=np.random.default_rng(0); k=((p.hi==1)|(rng.random(len(p))<.15)).values; sw=np.where(p.hi[k]==1,1,1/.15)
m=LogisticRegression(C=1,max_iter=1000,fit_intercept=False).fit(B[k],p.hi[k],sample_weight=sw); p['e']=m.predict_proba(B)[:,1]
def tab(nm,key):
    t=p.groupby(key).agg(n=('hi','size'),ev=('hi','sum'),exp=('e','sum'),idx=('idx','mean'),fn=('f_n','mean')); t['ratio']=t.ev/t.exp; print(nm); print(t[['n','ev','ratio','idx','fn']].round(2).to_string())
tab('history (main+continuation), against expected from depth and move number',pd.cut(p['hist'],[-40000,-16000,-8000,-4000,-1000,1000,4000,8000,16000,40000]))
tab('node type',np.where(p.pv==1,'pv',np.where(p.cut==1,'cut','all')))
tab('child-alpha',pd.cut(p.child-p.alpha,[-9999,-300,-200,-150,-100,-70,-45,-25,-13,0,25,60,120,9999]))
tab('see',p.see); 
q=p[p.exempt==0]; 
for a,b in ((3,6),(6,12),(12,99)):
    e=q[(q.idx>=a)&(q.idx<b)]; print('move',a,b-1,'share history>0 %.2f, ratio with/without %.2f'%((e.hpos).mean(), (e.hi[e.hpos==1].sum()/e.e[e.hpos==1].sum())/(e.hi[e.hpos==0].sum()/e.e[e.hpos==0].sum())))
