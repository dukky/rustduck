import numpy as np
P=lambda x:1/(1+np.exp(-np.clip(x,-3000,3000)/300)); J={}
for l in open('j1.txt'): k,m,s=l.split(); J.setdefault(int(k),{})[m]=float(s)
g=np.array([int(l.split(';')[0]) for l in open('pos1.txt')]); u,inv=np.unique(g,return_inverse=True); c=np.bincount(inv)
def L(f): x=np.array([0. if k not in J else P(max(J[k].values()))-P(J[k][l.split()[1]]) for k,l in enumerate(open(f))]); return np.bincount(inv,x)
N=[125,250,500,1000,2000]; C=[L(f'r/t1_{n}000') for n in N]; T={2:L('r/t2_1000000'),4:L('r/t4_1000000'),8:(L('r/t8_1000000')+L('r/t8b_1000000'))/2}
W=np.random.default_rng(3).integers(0,len(u),(4000,len(u))); x=np.log2(np.array(N)/1000)
def f(j):
    a=[100*v[j].sum()/c[j].sum() for v in C]; b=np.polyfit(x,np.log(a),1)
    return [b[0]]+[(np.log(100*T[t][j].sum()/c[j].sum())-b[1])/b[0] for t in T]+[100*(T[t][j].sum()-C[3][j].sum())/c[j].sum() for t in T]
B=np.percentile([f(j) for j in W],[2.5,97.5],0); v=f(np.arange(len(u)))
for n,a,lo,hi in zip(['log loss per doubling','doublings lost 2T','4T','8T','loss diff 2T','4T','8T'],v,*B): print(f'{n:24s} {a:+.3f} [{lo:+.3f}, {hi:+.3f}]')
