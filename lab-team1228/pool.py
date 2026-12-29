import numpy as np
P=lambda x:1/(1+np.exp(-np.clip(x,-3000,3000)/300))
def load(pos,jf):
    J={}
    for l in open(jf): k,m,s=l.split(); J.setdefault(int(k),{})[m]=float(s)
    g=[int(l.split(';')[0]) for l in open(pos)]
    return np.array(g),lambda f:np.array([0. if k not in J else P(max(J[k].values()))-P(J[k][l.split()[1]]) for k,l in enumerate(open(f))])
def ci(x,g):
    u,i=np.unique(g,return_inverse=True); c=np.bincount(i); s=np.bincount(i,x); W=np.random.default_rng(3).integers(0,len(u),(4000,len(u))); b=s[W].sum(1)/c[W].sum(1)
    return '%+.3f [%+.3f, %+.3f]'%(100*x.mean(),*(100*np.percentile(b,[2.5,97.5])))
g1,L1=load('pos1.txt','j1.txt'); g2,L2=load('pos2.txt','j2.txt')
b1=(L1('f/today')+L1('f/today2'))/2; b2=L2('s2_today')
import os
for a in sorted(os.listdir('f')):
    if not a.startswith(('old','today')): print('set1 vs both todays',a,ci(L1('f/'+a)-b1,g1))
for a in('vote','random'): print('both sets',a,ci(np.r_[L1('f/'+a)-b1,L2('s2_'+a)-b2],np.r_[g1,g2+100000]))
print('set2 ceiling: today minus one thread',ci(b2-L2('s2_one'),g2))
