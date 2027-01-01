import warnings; warnings.filterwarnings('ignore')
s=open('glfit.py').read(); exec(s[:s.index("X=np.stack")])
m0=d<=3; n=len(A); nid=root*2**31+node; nn=len(np.unique(nid))
def t(nm,f,ok):
    print(nm)
    for T in (-40,-20,0,10,20,30,40,60):
        p=ok&(f>T); print('   T %4d asked %.2f%%  right kept %.1f%%  survivors %.1f%%  depth 1: %.0f%% of asked, %.0f%% of right'%(T,100*p.mean(),100*r[p].sum()/r.sum(),100*w[p].sum()/w.sum(),100*(p&(d==1)).sum()/p.sum(),100*r[p&(d==1)].sum()/r[p].sum()))
h=np.clip(g1,-150,300)/2
t('now',sem+g1,m0)
t('A static+g/2+72 escape, see',sem+h+72*esc,m0&(see==1))
t('B A + 56 new attack',sem+h+72*esc+56*(att>0),m0&(see==1))
t('C B, see replaced by not onto a lesser attacker',sem+h+72*esc+56*(att>0),m0&(bad==0))
for T in (0,20,40): 
    u=np.unique(nid[m0]); v=np.unique(nid[m0&(sem+150+72+56>T)]); print('T',T,'nodes that could ask at all',len(v)/len(u), 'with real max', )
# cap on questions a node: first k in order
f=sem+h+72*esc+56*(att>0); ok=m0&(see==1)&(f>10); import collections; c=collections.Counter(); k=np.zeros(n)
for i in np.nonzero(ok)[0]: c[nid[i]]+=1; k[i]=c[nid[i]]
for K in (1,2,3,4,6,99): p=ok&(k<=K); print('at most',K,'a node: asked %.2f%% right %.1f%%'%(100*p.mean(),100*r[p].sum()/r.sum()))
