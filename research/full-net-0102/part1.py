import sys; sys.argv=sys.argv[:1]
import os
import an
if 'c2' not in an.NETS: raise SystemExit('c2 missing')
import numpy as np
from an import *
trn=lambda f: load(f,f+'.rfp')
own_s=[trn(x) for x in ('D2021.train','D2022.train','D2027.train')]; t_s=[trn(x) for x in ('t80-2024-02-feb','t80-2024-04-apr')]
g10=load('val-g10'); g11=load('val-g11',cut=(0,500000)); mar=load('val-t80-mar')
OS,OU,TS,TU=join(own_s),join([g10,g11]),join(t_s),mar
X=dict(jan=trn('t80-2024-01-jan'),y23=join([load('t80-2023-11-nov','t80-2023-11-nov.rfp'),load('t80-2023-12-dec','t80-2023-12-dec.rfp')]),
 late_s=join([trn(x) for x in ('D2058','D2071','D2072')]),late_u=join([load(x,x+'.rfp') for x in ('D2080','D2081','D2082','D2100')]))
print('positions, games, mean weight, men'); 
for n,s in dict(own_seen=OS,own_unseen=OU,t80_seen=TS,t80_mar=TU,**X).items(): print(f'{n:10} {s.n:8} {s.g[-1]+1:7} {s.w.mean():.3f} {s.men.mean():.1f} loss '+' '.join(f"{k}={1e6*(s.w*s.l[k]).sum()/s.w.sum():.0f}" for k in s.l))
print('reads by the full nets of seen positions:',np.bincount(OS.full),np.bincount(TS.full),' by the small:',np.bincount(OS.small),np.bincount(TS.small))
f=lambda x:f'{x[0]:+.2f} [{x[0]-x[1]:+.2f}, {x[0]+x[1]:+.2f}]'
def both(a,b,wa=.43):
    return wa*a[0]+(1-wa)*b[0], np.hypot(wa*a[1],(1-wa)*b[1])
fulls=[n for n in ('bl','main','e32','e4') if n in NETS]; J=['judge']+(['tiny'] if 'tiny' in NETS else [])
for W in (True,False):
  print('\n== gap %, weighted by chance of training' if W else '\n== unweighted')
  for j in J:
    for n in fulls+(['judge'] if j=='tiny' else []):
      a=gap(OU,OS,n,j,None,OS.small==0,W); b=gap(TU,TS,n,j,None,TS.small==0,W); c=gap(X['y23'],TS,n,j,None,TS.small==0,W); d=gap(X['late_u'],X['late_s'],n,j,None,X['late_s'].small==0,W)
      print(f'{n:5} v {j:5} own {f(a)} leela {f(b)} BOTH {f(both(a,b))} | 2023 {f(c)} newer own {f(d)}')
print('\n== same chunks, same games: how often read. Loss of net / judge, relative to the least read, weighted')
for nm,s in (('own',join(own_s+[X['late_s']])),('leela',join(t_s+[X['jan']]))):
  base=s.small==0
  for n in fulls:
    lo=min(np.unique(s.full[base])); out=[]
    for k in np.unique(s.full[base]):
      m=base&(s.full==k); r=ratio(s,n,'tiny' if 'tiny' in NETS else 'judge',m); r0=ratio(s,n,'tiny' if 'tiny' in NETS else 'judge',base&(s.full==lo)); out.append(f'{k}x ({m.mean():.2f}) {100*(r[0]-r0[0]):+.2f}±{196*np.sqrt(r[1]+r0[1]):.2f}')
    print(nm,n,' | '.join(out))
  for q in ('c1','c2'):
    m1=s.small>0; ref='tiny' if 'tiny' in NETS else 'bl'
    a,b=ratio(s,q,ref,s.ctlres==0),ratio(s,q,ref,(s.ctlres>=2))
    print(nm,q,f'seen once v never (same games) against {ref}: {100*(a[0]-b[0]):+.2f} ± {196*np.sqrt(a[1]+b[1]):.2f}')
print('\n== by men, gap v judge, weighted')
for lo,hi in ((3,8),(9,14),(15,20),(21,26),(27,32)):
  i=lambda s:(s.men>=lo)&(s.men<=hi)
  for n in fulls[:2]:
    a=gap(OU,OS,n,'judge',i(OU),i(OS)&(OS.small==0)); b=gap(TU,TS,n,'judge',i(TU),i(TS)&(TS.small==0)); print(f'{lo}-{hi} {n:5} own {f(a)} leela {f(b)} both {f(both(a,b))}')
