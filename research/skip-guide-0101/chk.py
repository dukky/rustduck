# chk.py : do the engine's marks equal the fit's? (rows of a build with 45 columns)
import numpy as np, ld
ld.MC=ld.MC[:-2]+['mark']+ld.MC[-2:]; ld.M.update({c:i for i,c in enumerate(ld.MC)})
def load(name):
    m=np.fromfile(name+'.m',np.int16).reshape(-1,45); dt=np.dtype([('h',np.int16,20),('b',np.uint8,1088)]); n=np.fromfile(name+'.n',dt); return m,m[:,0].astype(int)+(m[:,1].astype(int)<<15)-1,np.array(n['h']),np.array(open(name+'.r').read().split(),int),n
import forms,add; forms.load=load; forms.MC=ld.MC
D,W=forms.view('k0'); Z=add.bins(D); L=[l.split() for l in open('full.txt')]; z=int(L[0][0])
for l in L[1:-1]: z=z+np.array(l[1:],int)[add.idx(Z,l[0].split(',')[:-1])]
z=z+np.array(L[-1][1:],int)[((Z['d'].astype(int)*12+Z['p'])*5+Z['c'])*4+Z['E']]
d=z-D['mark']; print(len(d),'equal',(d==0).mean()); b=np.nonzero(d)[0]; r=np.random.RandomState(1).permutation(b)[:12]
for k in D:
    if len(b) and k not in('v0','v1','cse','cost','ctd','cts'): print(k,D[k][r].astype(int))
print(d[r]); print('share by pos==1',(D['pos'][b]==1).mean(),'rk',np.bincount(D['rk'][b].astype(int))/np.bincount(D['rk'].astype(int)))
