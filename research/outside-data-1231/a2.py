from vl import *
W=lambda p:np.where(s==1,p,1-p)   # White's view
Sw=W(S); Rw=W(R); g=game; ng=g[-1]+1; cnt=np.bincount(g)
def cen(e,h=g): c=np.bincount(h); return e-(np.bincount(h,e)/c)[h]
h10=block*1000+0; run=np.arange(len(g))-np.r_[0,np.cumsum(cnt)][g]; _,g10=np.unique(g*100+run//10,return_inverse=True)
lev=4*Sw*(1-Sw)
def meas(v):
    vw=v*s; p=sg(vw*scale(vw,U*0+W(U))); q=sg(vw*scale(vw,Sw)); o=sg(vw*scale(vw,Rw)); e=q-Sw
    return {'val':(p-W(U))**2,'score':e**2,'result':(o-Rw)**2,'C game-centred':cen(e)**2,'game mean':(e-cen(e))**2,'centred in 10':cen(e,g10)**2,'level':lev*(p-W(U))**2}
M={n:meas(v) for n,(v,_) in N.items()}
al={'g18':'h1024','h1536-g18':'h1536','kb64a-full':'kb64a','EMBED':'new'}
X={}
for n in M:
    m=n if n=='EMBED' else n.split('-',1)[1]
    for z in('data-','inputs-','test-'): m=m.replace(z,'')
    X[al.get(m,m)]=M[n]
P=[r for r in csv.DictReader(open('pairs.tsv'),delimiter='\t') if r['dev'] in X and r['base'] in X]
print(len(P),'pairs; missing',[(r['test'],r['dev'],r['base']) for r in csv.DictReader(open('pairs.tsv'),delimiter='\t') if r not in P])
e=np.array([float(r['elo'])-65*np.log2(float(r['nodes'])/1e5) for r in P]); sd=np.array([float(r['pm'])/1.96 for r in P]); fm=np.array([r['family'] for r in P])
sc=lambda r,s_:max(0,(r**2-s_**2).mean())**.5; cl=lambda x,y:(x*y).sum()/(x*x).sum()
rng=np.random.default_rng(1); Bt=rng.multinomial(ng,np.ones(ng)/ng,300)
def row(nm,x,ns):
    c=cl(x,e); r=e-c*x; nr=fm!='relations'; cn=cl(x[nr],e[nr]); o=np.zeros(len(e))
    for f in set(fm): t=fm==f; o[t]=e[t]-cl(x[~t],e[~t])*x[t]
    dd=fm=='data and target'
    print(f'{nm:16s} Elo/% {c:6.1f} scatter {sc(r,sd):5.1f} | no relations {cn:6.1f}/% {sc((e-cn*x)[nr],sd[nr]):5.1f}, own noise {abs(cn)*np.sqrt((ns[nr]**2).mean()):4.1f} Elo | families out {sc(o,sd):5.1f} (no rel. {sc(o[nr],sd[nr]):.1f}) | corr data {np.corrcoef(x[dd],e[dd])[0,1]:+.2f}')
D={}
for m in M['EMBED']:
    x=[];ns=[]
    G={n:np.bincount(g,X[n][m]) for n in X}
    for r in P:
        a,b=G[r['base']],G[r['dev']]; x.append(100*np.log(a.sum()/b.sum())); ns.append((100*np.log((Bt@a)/(Bt@b))).std())
    D[m]=(np.array(x),np.array(ns)); row(m,*D[m])
if __name__=='__main__':
    for i,r in enumerate(P): print(r['test'],r['dev'],r['base'],f'{e[i]:+.1f}',fm[i],*[f'{D[m][0][i]:+.2f}({D[m][1][i]:.2f})' for m in D])
