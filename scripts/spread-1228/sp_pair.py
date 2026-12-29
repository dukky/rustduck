# sp_an.py <arms file> <out files...>: loss, nodes and equivalent ordinary nodes. Arms file: names on one line; several runs = several lines "prefix: names"
import sys,glob,math,numpy as np
rng=np.random.default_rng(2)
runs=[l.split() for l in open(sys.argv[1]) if l.strip()]
mv={};val={};names=[]
for q in runs:
    pre=q[0].rstrip(':');arms=q[1:]
    for a in arms: names.append(a)
    for f in sorted(glob.glob(pre+'.*.txt')):
        for l in open(f):
            p=l.split(' | ')
            if len(p)!=len(arms)+1: continue
            r=int(p[0]); e=[x.split() for x in p[1:]]
            j=len({x[0] for x in e})>1
            for a,x in zip(arms,e):
                mv.setdefault(r,{})[a]=(x[0],int(x[2]),int(x[3]),float(x[4]))
                if j: val.setdefault(r,{})[x[0]]=float(x[1])
rs=[]
for r,d in mv.items():
    if len(d)<len(names): continue
    m={x[0] for x in d.values()}
    if len(m)>1 and not m<=set(val.get(r,{})): continue
    rs.append(r)
L=np.zeros((len(rs),len(names)));N=L.copy();T=L.copy()
for i,r in enumerate(rs):
    d=mv[r];v=val.get(r,{});top=max([v[x[0]] for x in d.values()] ) if len({x[0] for x in d.values()})>1 else 0
    for k,a in enumerate(names):
        x=d[a];L[i,k]=100*(top-v.get(x[0],top) if v else 0);N[i,k]=x[1];T[i,k]=x[2]
O=[k for k,a in enumerate(names) if a.startswith('o')]
TT=[k for k,a in enumerate(names) if a[0]=='T']
def eq(ix,k,O=O):
    l=L[ix].mean(0);n=N[ix].mean(0); x=np.array([math.log2(n[o]) for o in O]);y=np.array([l[o] for o in O]);q=np.argsort(x);x=x[q];y=y[q]
    # a straight line of loss in log2 nodes near the budget is steadier than the raw points
    c=np.polyfit(x,y,2 if len(x)>4 else 1); g=np.linspace(x[0]-3,x[-1]+4,1401); f=np.polyval(c,g)
    if len(c)==3 and c[0]>0: f=np.where(g>-c[1]/2/c[0],f.min(),f)
    w=np.argmax(f<=l[k]) if (f<=l[k]).any() else len(g)-1
    return n[k]/2**g[w]
base=names.index('o1') if 'o1' in names else O[0]
B=[rng.integers(0,len(rs),len(rs)) for _ in range(600)]
def g(ix,a): return math.log2(max(eq(ix,names.index(a)),1e-3))
al=np.arange(len(rs)); sh=[g(i,'F')/g(i,'P') for i in B]
print('share of gain kept by F: %.2f [%.2f, %.2f]'%(g(al,'F')/g(al,'P'),*np.percentile(sh,[2.5,97.5])))
for a,b in (('Fu','F'),('I','P'),('F','CF'),('C','P'),('S','P'),('P','T1'),('P','T.5'),('F','T.5')):
    d=L[:,names.index(a)]-L[:,names.index(b)];m=[d[i].mean() for i in B]
    print(a,'-',b,'loss %+.3f [%+.3f, %+.3f] nodes %d %d'%(d.mean(),*np.percentile(m,[2.5,97.5]),N[:,names.index(a)].mean(),N[:,names.index(b)].mean()))
