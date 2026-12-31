import re,numpy as np
rows=[]
for l in open('fitpairs3-result.txt'):
    m=re.match(r'^(\d+)\s+(\S+)\s+(\S+)\s+([+-][\d.]+)\s+(.*?)\s+(layout|data and target|size, head, length|relations)$',l)
    if m: rows.append((m[1],m[2],m[3],float(m[4]),*map(float,m[5].split()),m[6]))
    if l.startswith('all pairs, the') : break
pm={l.split('\t')[0]:float(l.split('\t')[7])/1.96 for l in open('pairs.tsv').read().splitlines()[1:]}
e=np.array([r[3] for r in rows]);M0=np.array([r[4] for r in rows]);val=np.array([r[10] for r in rows]);M2=np.array([r[6] for r in rows]);fm=np.array([r[11] for r in rows]);s=np.array([pm[r[0]] for r in rows]);cap=np.array([r[1]=='captures-s1' for r in rows])
sc=lambda r,s_:max(0,(r**2-s_**2).mean())**.5; cl=lambda x,y:(x*y).sum()/(x*x).sum()
def ev(xs,k):
    e_,s_,f_=e[k],s[k],fm[k]; X=[x[k] for x in xs]
    fit=np.mean([cl(x,e_)*x for x in X],0); o=np.zeros(len(e_)); nr=f_!='relations'
    for f in set(f_): t=f_==f; o[t]=np.mean([cl(x[~t],e_[~t])*x[t] for x in X],0)
    fn=np.mean([cl(x[nr],e_[nr])*x[nr] for x in X],0)
    return f'all {sc(e_-fit,s_):5.1f} no-rel {sc(e_[nr]-fn,s_[nr]):5.1f} fam-out {sc(e_-o,s_):5.1f} fam-out no-rel {sc((e_-o)[nr],s_[nr]):5.1f}'
print(len(e))
for nm,k in(('with captures',~cap|cap),('without',~cap)):
    for n,x in(('val',[val]),('M0',[M0]),('D val+M0',[val,M0]),('val+M0+M2',[val,M0,M2])): print(nm,n,ev(x,k))
base=np.array([r[2] for r in rows]); 
for nm,k0 in(('with captures',np.arange(len(e))),('without',np.flatnonzero(~cap))):
  ub=sorted(set(base[k0])); rng=np.random.default_rng(3); out={'val':[],'M0':[]}
  def f(x,i): return cl(x[i],e[i])*x[i]
  for _ in range(4000):
    i=np.concatenate([k0[base[k0]==b] for b in rng.choice(ub,len(ub))])
    d=sc(e[i]-(f(val,i)+f(M0,i))/2,s[i])
    for n,x in(('val',val),('M0',M0)): out[n].append(d-sc(e[i]-f(x,i),s[i]))
  for n in out: print(nm,'D less',n,np.round(np.percentile(out[n],[2.5,50,97.5]),1))
