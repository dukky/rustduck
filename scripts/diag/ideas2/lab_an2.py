import numpy as np
K=400.; sg=lambda x:1/(1+np.exp(-x/K))
def load(f):
    S=[]
    for l in open(f):
        a,b=l.split(' | '); v=[float(x) for x in a.split()[1:]]; S.append(v+[sum(c.isalpha() for c in b.split()[0])])
    return np.array(S)
G={k:load(f) for k,f in (('own','own.q00.flag'),('t80','t80.p00.flag'),('search','srch.p00.flag'))}
rng=np.random.default_rng(2)
def go(name,sel):
    H={}
    for k,s in G.items():
        q=s[sel(s)]; H[k]=((sg(q[:,0])-sg(q[:,1]))**2,(np.minimum(q[:,4]//6,5)*8+np.minimum(np.abs(q[:,1])//100,7)).astype(int)); print(name,k,'kept %.0f%%'%(100*len(q)/len(s)),'n',len(q),'mse %.5f median |err| %.4f'%(H[k][0].mean(),np.median(H[k][0]**.5)))
    es,cs=H['search']
    for k in('own','t80'):
        e,c=H[k]
        def r(i,j):
            h=np.bincount(cs[i],minlength=48)/len(i); w=np.bincount(c[j],minlength=48)/len(j); ok=(w>0)&(h>0); x=np.where(ok,h/np.maximum(w,1e-12),0)[c[j]]; return es[i][ok[cs[i]]].mean()/((e[j]*x).sum()/x.sum())
        a=np.arange(len(es)),np.arange(len(e)); b=[r(rng.integers(0,len(es),len(es)),rng.integers(0,len(e),len(e))) for _ in range(300)]
        print(name,'search/'+k,'matched ratio %.2f [%.2f %.2f]'%(r(*a),*np.percentile(b,[2.5,97.5])))
go('all |s|<2000',lambda s:(np.abs(s[:,:2])<2000).all(1))
go('quiet, |s|<600',lambda s:(s[:,2]==0)&(s[:,3]==0)&(np.abs(s[:,1])<600))
