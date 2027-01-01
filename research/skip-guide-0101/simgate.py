# simgate.py : the whole rule on the logs: in each node the first dropped quiet that passes the gate and survives the captures is kept (one a node)
from forms import *; import re
D,W=view(sys.argv[1]); s=np.isin(D['code'],[1,2,6,7])&(D['chk']==0)&(D['cls']>=4); D={k:v[s] for k,v in D.items()}
G={}; exec('\n'.join(l.replace('pub(super) const ','').replace('pub(super) static ','') if False else re.sub(r'pub\(super\) (const|static) (\w+): [^=]+= (.*);',r'\2=\3',l) for l in open('../skip-guide/src/survive_light.rs') if l.startswith('pub')),G); G={k:np.array(v) for k,v in G.items() if k[0]!='_'}
i=lambda k:D[k].astype(int); se,g=D['se'],D['ans']; d=np.minimum(i('n_depth'),8); k=i('pk'); f=np.where(i('fl')==2,1,i('fl')); t=np.where(i('tl')==2,1,i('tl')); m=np.searchsorted([-400,-250,-180,-140,-110,-85,-65,-50,-37,-25,-15,-6,3,12,25,45,80],se,'right')
sc=G['BIAS']+G['MARGIN'][d,m]+G['NODE'][i('kind')+2*i('imp')]+G['TO'][k,i('to')]+G['STATE'][k,f,t]+G['NEAR'][d,((se+g).clip(-305,225).astype(int)+305)//5]
surv=(D['cv']>0)&(D['cq']>0); w=W[d]; nd=D['node']; o=np.lexsort((D['pos'],nd)); truth=D['truth']>0; low=D['n_high']==0; found=D['first']>0
def sim(p):
    q=o[p[o]]; n=nd[q]; st=np.r_[True,n[1:]!=n[:-1]]; sv=surv[q].astype(int); c=np.cumsum(sv)-sv; base=np.maximum.accumulate(np.where(st,c,0)); before=c-base; ask=before==0; kept=ask&(sv>0); K=q[kept]
    return ask.sum(),len(K),truth[K].sum(),low[K].sum(),(w*truth)[K].sum(),(w*low)[K].sum(),(truth&found)[K].sum(),found[K].sum()
B=sim(np.ones(len(sc),bool)); print('all dropped',len(sc),'asked',B[0],'kept',B[1],'right',B[2],'at a lost node',B[3])
for nm,p in [(f'theirs {a}',se+g+a>0) for a in(0,7,15,30)]+[(f'light {a}',sc+a>=0) for a in(205,225,240,250,275,300)]+[(f'their gain and light {a}',(sc+a>=0)&(se+g+30>0)) for a in (240,275,300)]:
    r=sim(p); print(f'{nm:28} asked {r[0]/len(sc)*100:5.2f}% kept {r[1]/B[1]*100:3.0f}% right ones {r[2]/B[2]*100:3.0f}% (weighted {r[4]/B[4]*100:3.0f}%) | of the kept {r[2]/r[1]*100:3.0f}% right, {r[3]/r[1]*100:3.0f}% at a lost node, found by the cold search {r[7]/r[1]*100:.0f}%')
