import sys; sys.argv=['x','data']
from an import *
R3=raw('A3');S3=raw('S3');RP=raw('P')
Vs={'A':VA,'S':VS,'A3':{a:P(v) for a,v in R3.items()},'S3':{a:P(v,SS) for a,v in S3.items()},'P':{a:P(v) for a,v in RP.items()}}
D={k:diffs(v) for k,v in Vs.items()}
print('sd',{k:round(float(np.mean(v.std(1))),2) for k,v in D.items()})
print(np.round(np.corrcoef([v.ravel() for v in D.values()]),3))
x=np.abs(D['A']); s2=(D['A']**2)
for c in (2,5,10,20): print('share of variance from |d|>',c,round(float(s2[x>c].sum()/s2.sum()),2),'positions %.2f%%'%(100*(x>c).mean()),'sd capped',round(float(np.clip(D['A'],-c,c).std(1).mean()),2))
for a in('c93-50k','c93-150k','c93-200k'): 
    d=diffc(VA,a,'c93'); print(a,'sd',d.std(),[ '%.3f'%np.clip(d,-c,c).mean() for c in(2,5,10,100)],[ '%.3f'%(np.clip(d,-c,c).std()/500**.5) for c in(2,5,10,100)])
j=PAIRS.index(next(p for p in PAIRS if p[0]=='214'))
print('214',{k:boot(v[j])[0] for k,v in D.items()})
for q in range(4): print('quarter',q,'sd',D['A'][:,quarter==q].std().round(2), 'abs ',np.abs(D['A'][:,quarter==q]).mean().round(3))
for lo,hi in((0,.1),(.1,.3),(.3,.7),(.7,.9),(.9,1)): 
    m=(p0>=lo)&(p0<hi); print(lo,m.mean().round(2),'sd',D['A'][:,m].std().round(2))
