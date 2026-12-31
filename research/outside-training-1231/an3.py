src=open('an2.py').read(); exec(src[:src.index("for n in ('kb64a-full'")])
def tab(lab,m):
    print(f'\n{lab}: {m.sum()} positions')
    for n in ('old','kb64a-full','a-s1','a-s2','new','rel512c','h1024-rel512c'): print(f'  {n:14s}{1e3*(E[n][m]**2).mean():7.2f}',end='')
    print()
    for a,b,w in [('a-s1','a-s2',.5),('old','kb64a-full',.5),('h1024-rel512c','rel512c',.5),('new','old',.35),('new','rel512c',.35),('new','h1024-rel512c',.35)]:
        ea,eb=E[a][m],E[b][m]; x=((1-w)*ea+w*eb)**2; idx=rng.integers(0,m.sum(),(400,m.sum())); bs=100*(x[idx].mean(1)/(ea**2)[idx].mean(1)-1)
        print(f'  {a}+{b} w{w}: disagreement {100*((ea-eb)**2).mean()/((ea**2+eb**2).mean()/2):.0f}%, v first {100*(x.mean()/(ea**2).mean()-1):+.1f} [{np.percentile(bs,2.5):+.1f},{np.percentile(bs,97.5):+.1f}], v mean {100*(x.mean()/((1-w)*(ea**2).mean()+w*(eb**2).mean())-1):+.1f}')
p=S['new']; tab('all',p>-1); tab('new net between 0.2 and 0.8',abs(p-.5)<.3); tab('0.35 to 0.65',abs(p-.5)<.15); tab('outside 0.2-0.8',abs(p-.5)>=.3)
fens=[l for l in open('q.fen')]; pc=np.array([sum(c.isalpha() for c in l.split()[0]) for l in fens]); tab('over 16 men',pc>16); tab('8 to 16',(pc>7)&(pc<17)); 
# three nets
for l in (['new','rel512c','h1024-rel512c'],['new','rel512c'],['new','h1024-rel512c','kb64a-full'],['new','rel512c','h1024-rel512c','kb64a-full','old']):
    for m,q in (('all',p>-1),('0.2-0.8',abs(p-.5)<.3)):
        x=np.mean([E[n][q] for n in l],0)**2; b=E['new'][q]**2; idx=rng.integers(0,q.sum(),(400,q.sum())); bs=100*(x[idx].mean(1)/b[idx].mean(1)-1); print(m,l,f'{100*(x.mean()/b.mean()-1):+.1f} [{np.percentile(bs,2.5):+.1f},{np.percentile(bs,97.5):+.1f}]')
