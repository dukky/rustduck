# m50k.py : the Monte Carlo engine with 50,000 simulations a move on the laptop, 2 processes; then the same moves judged by A
import os,sys,arms
from multiprocessing import Pool
def j(s):
    f=f'out/m50k.{s}'
    if os.path.exists(f): return
    g=arms.eng('m'); r=[]
    for i in range(s,min(s+125,4250)): m,sc,n,t=g.go(arms.P[i],'nodes 50000'); r.append(f'{i} {m} {sc} {n} {t:.5f}\n')
    g.w('quit'); open(f+'t','w').writelines(r); os.rename(f+'t',f)
if __name__=='__main__':
    os.makedirs('out',exist_ok=True)
    with Pool(2) as p: p.map(j,range(0,4250,125),1)
    sys.path.insert(0,'.'); import shutil
    have={n:set() for n in 'AS'}
    for l in open('../have.txt'): n,i,m=l.split(); have[n].add((int(i),m))
    import glob
    for f in glob.glob('../data/new/jud/*'):
        for l in open(f): i,m,_=l.split(); have[f.split('/')[-1][0]].add((int(i),m))
    want={(int(l.split()[0]),l.split()[1]) for f in glob.glob('out/m50k.*') for l in open(f)}
    os.makedirs('jud',exist_ok=True); J=[]
    for n,b,nodes,o in (('A','rd-mac',1000000,{'Hash':64}),('S','sf19',300000,{'Hash':64})):
        t=sorted(x for x in want if x not in have[n]); print(n,len(t),flush=True); J+=[(n,b,nodes,o,t[k:k+40],f'm50k{k}') for k in range(0,len(t),40)]
    with Pool(2) as p: p.map(arms.jud,J,1)
    print('done')
