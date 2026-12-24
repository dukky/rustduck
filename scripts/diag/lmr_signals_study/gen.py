"""Study scripts behind src/lmr_net_weights.rs and LMR_FORMS, kept as they ran (paths are relative to a scratch folder
holding data/, data2/, data3/ from ../lmr_signals_play.py and a link wt-lmr to the checkout; numpy, pandas,
scikit-learn and scipy). mlp2.py trains the net, gen.py writes the weights, held.py checks forms 1 and 2.
"""
import warnings; warnings.filterwarnings('ignore')
from mlp import *
o=pickle.load(open('mlp2.pkl','rb')); h,seed,K,co,cols,m=[x for x in o if x[0]==12 and x[1]==1 and x[2]==2][0]
W1,W2=m.coefs_; b1,b2=m.intercepts_; q=lambda a:np.round(np.asarray(a)*1024).astype(int)
print('max',abs(W1).max(),abs(W2).max(),abs(b1).max())
open('wt-lmr/src/lmr_net_weights.rs','w').write('// Generated from our own searches; units of 1/1024. See lmr_net.rs.\nconst INPUTS: usize = %d;\nconst HIDDEN: [[i32; INPUTS]; %d] = [\n%s];\nconst HIDDEN_BIAS: [i32; %d] = %s;\nconst OUT: [i32; %d] = %s;\nconst OUT_BIAS: i32 = %d;\nconst PLIES_PER_NAT: i32 = %d;\n/// Takes the net\'s mean back out: 1, ln d, ln m, ln d * ln m.\npub(crate) const CENTRE: [i32; 4] = %s;\n'%(len(cols),h,''.join('    %s,\n'%q(W1[:,j]).tolist() for j in range(h)),h,q(b1).tolist(),h,q(W2[:,0]).tolist(),int(q(b2)[0]),K,np.round(co).astype(int).tolist()))
s=Set('data3/a'); a=~devmask(s); n0,q0=s.nm(s.raw,a); v=lin(s)@co+K*1024*m.predict(inp(s.d)[cols]); cell=s.raw-s.center(s.raw); V=s.center(v)
order=np.argsort(s.key,kind='stable'); kk=s.key[order]; st=np.searchsorted(kk,np.arange(kk.max()+2))
for seed in range(5):
    r=np.random.default_rng(seed); out=np.empty(len(V))
    for c in range(len(st)-1):
        ix=order[st[c]:st[c+1]]
        if len(ix): out[ix]=V[r.choice(ix,len(ix),p=s.wt[ix]/s.wt[ix].sum())]
    print('net, redrawn in the cell %+.1f%%'%(100*(s.equal(cell+out,a,n0)[0]/q0-1)))
print('net centred %+.1f%%'%(100*(s.equal(cell+V,a,n0)[0]/q0-1)), 'sd %.2f plies'%(np.sqrt(np.average(V**2,weights=s.wt))/1024))
r=np.clip((v+512)//1024,0,s.cap)
for nm,rr in (('today',s.d.r.values),('net',r)): print(nm,'share at 0,1,2,..',[round(np.average(rr==k,weights=s.wt),2) for k in range(9)],'mean',np.average(rr,weights=s.wt).round(2))
