import sys; sys.argv=['x','data']
from an import *
def cov(D,w=None): m,b=boot(D,w); return m,np.cov(b.T),b
def show(nm,r): print(f'{nm:34s} b {r[0]:.1f} [{r[1][0]:.1f}, {r[1][1]:.1f}]  t {r[2]:.0f} [{r[3][0]:.0f}, {r[3][1]:.0f}]  L {r[4]:.2f}',flush=True)
al=np.ones(len(elo),bool); core=np.abs(elo)<=60
m,C,b=cov(DA); sm=C.diagonal()**.5
fc=lambda r: 100*r[0] if np.isfinite(r[0]) else 0.
print('SIGN: pairs with |Elo|>5, right sign %d of %d; gain clear of zero: %d right, %d wrong'%((np.sign(m)==np.sign(elo))[np.abs(elo)>5].sum(),(np.abs(elo)>5).sum(),((np.sign(m)==np.sign(elo))&(np.abs(m)>1.96*sm)&(np.abs(elo)>5)).sum(),((np.sign(m)!=np.sign(elo))&(np.abs(m)>1.96*sm)&(np.abs(elo)>5)).sum()))
for lo,hi in((5,15),(15,45),(45,99)): k=(np.abs(elo)>lo)&(np.abs(elo)<=hi); print(' ',lo,hi,(np.sign(m)==np.sign(elo))[k].sum(),'of',k.sum())
print('correlation of gain and Elo %.2f, expected from chance alone %.2f'%(np.corrcoef(m,elo)[0,1],(max(0,1-(sm**2).mean()/m.var())*(1-(se**2).mean()/elo.var()))**.5))
print('FAMILIES'); F=list(dict.fromkeys(fam))
base=fit(m,C,al); show('all',base); show('within 60',fit(m,C,core))
for f in F:
    a=fit(m,C,fam==f); o=fit(m,C,fam!=f); show(f+' alone',a); show('  without it',o)
    e=elo[fam==f]-fc(o)*m[fam==f]; s=(se**2+(fc(o)*sm)**2)[fam==f]; print('   forecast from the rest: mean error %+.1f Elo, rms %.1f, expected by chance %.1f'%(e.mean(),(e**2).mean()**.5,s.mean()**.5))
S=~np.isin(fam,['smallnets','bignets']); show('search changes',fit(m,C,S)); show('nets',fit(m,C,~S))
print('RESIDUALS beyond 2 sigma'); r=elo-fc(base)*m; sd=(se**2+(fc(base)*sm)**2)**.5
for j in np.argsort(-np.abs(r/sd))[:6]: print('  ',PAIRS[j][0],PAIRS[j][2],PAIRS[j][3],'Elo %+.1f forecast %+.1f z %.1f'%(elo[j],fc(base)*m[j],r[j]/sd[j]))
print('KIND OF POSITION, factor b with all pairs (gain a position of that kind), and share of the gain there')
K={'quarter %d'%q:quarter==q for q in range(4)}; K.update({'plies<=24':ply<=24,'level .3-.7':(p0>.3)&(p0<.7),'edge .1-.3/.7-.9':((p0>.1)&(p0<=.3))|((p0>=.7)&(p0<.9)),'decided':(p0<=.1)|(p0>=.9)})
for k,w in K.items(): show('%s (%.0f%%)'%(k,100*w.mean()),fit(*cov(DA,w*1.)[:2],al))
print('JUDGES'); 
for k,D in(('A',DA),('S',DS),('mean',(DA+DS)/2)): show(k,fit(*cov(D)[:2],al))
print('WEIGHTINGS: chosen on X (likelihood), tested on Y')
def cap(D,c): return np.clip(D,-c,c)
def big(D,c): return D*(np.abs(D)>c)
W0={'equal':(DA,None),'4p(1-p)':(DA*4*p0*(1-p0),None),'errors >2 only':(big(DA,2),None),'capped 10':(cap(DA,10),None),'capped 5 (after the pilot)':(cap(DA,5),None),'both judges':((DA+DS)/2,None),'S wdl':(DW,None)}
for a in(0,.5,2): W0['middle x%g'%a]=(DA,np.where((quarter==1)|(quarter==2),1.,a))
X,Y=half=='X',half=='Y'
for k,(D,w) in W0.items(): mm,CC,_=cov(D,w); show(k+' X',fit(mm,CC,X)); show(k+' Y',fit(mm,CC,Y))
print('NODES'); 
for a in('c93-50k','c93-150k','c93-200k'):
    for k,D in(('A',diffc(VA,a,'c93')),('S',diffc(VS,a,'c93'))):
        mm,bb=boot(D); print(a,k,'%+.3f [%+.3f, %+.3f]'%(mm[0],*np.percentile(bb,[2.5,97.5])))
print('JUDGE TASTE'); RP=raw('P'); VP={a:P(RP[a]) for a in('main','prev','n-rel512c','n-as1')}
for a,c in(('main','prev'),('n-rel512c','n-as1')):
    o=[]
    for k,V in(('new-net judge',VA),('old-net judge',VP),('Stockfish',VS)): mm,bb=boot(diffc(V,a,c)); o.append(k+' %+.3f [%+.3f, %+.3f]'%(mm[0],*np.percentile(bb,[2.5,97.5])))
    mm,bb=boot(diffc(VA,a,c)-diffc(VP,a,c)); print(a,c,*o,'| new minus old judge %+.3f [%+.3f, %+.3f]'%(mm[0],*np.percentile(bb,[2.5,97.5])),flush=True)
print('CLOSING: a study gain g with standard error s, true Elo = b g + t')
print('CHANCE of one pair, all positions: mean SE %.4f, x b = %.0f Elo (1.96x: %.0f)'%(sm.mean(),fc(base)*sm.mean(),1.96*fc(base)*sm.mean()))
for k,w in (('all',np.ones(n)),('first quarter',(quarter==0)*1.),('level',K['level .3-.7']*1.),('both judges',None)):
    mm,CC,_=cov((DA+DS)/2) if w is None else cov(DA,w); f=fit(mm,CC,al); N_=n if w is None else w.sum(); s1=(CC.diagonal().mean()*N_)**.5
    print('  %-14s spread a position %.2f, b %.1f; positions for ±10 Elo (95%%): %d'%(k,s1,f[0],(1.96*s1*f[0]*100/10)**2))
print('distinct judged moves a pair: share differing %.3f'%np.mean([[M[p[2]][i][0]!=M[p[3]][i][0] for i in N] for p in PAIRS]))
print('Theory: own moves a game %.0f'%(gl.mean()/2))
th=np.isin([p[0] for p in PAIRS],['175','185','186','214','205'])
for k,D in(('A',DA),('S',DS)): show('without attack-input nets, '+k,fit(*cov(D)[:2],~th)); show('only attack-input nets, '+k,fit(*cov(D)[:2],th))
