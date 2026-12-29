# overlap.py COUNT : share of a search's positions that are also in the one-thread tree (seed 0) at that depth or more; one thread with evaluations changed by up to 1 centipawn (seeds 1, 2) against 8 threads
import os,collections,sys,numpy as np
from eng import *
P=[l.rstrip().split(';') for l in open('pos1.txt')]; P=P[::len(P)//int(sys.argv[1])]
def mk(t,**env):
    os.environ.update(env); e=Eng('./log2-bin',[('Hash',64),('Threads',t)]); [os.environ.pop(k) for k in env]; return e
A={'one seed 0':mk(1,TEAMSET_OUT='/dev/shm/st_a')}
for s in (0,1,2,3): A[f'one seed {s} against it' if s else 'one seed 0 again']=mk(1,TEAMSET_IN='/dev/shm/st_a',RUSTDUCK_ENOISE=str(s))
A['one Zobrist seed 5']=mk(1,TEAMSET_IN='/dev/shm/st_a',RUSTDUCK_ZSEED='5')
A['8 threads']=mk(8,TEAMSET_IN='/dev/shm/st_a')
R={a:[] for a in A}
for _,p in P:
    for a,e in A.items():
        e.new(); e.w('position '+p); e.w('go nodes 1000000')
        while not (l:=e.p.stdout.readline()).startswith('bestmove'):
            x=l.split()
            if 'teamsum' in x: R[a].append([int(x[x.index(k)+i]) for k in('low','mid','high') for i in(1,2,3)]+[int(x[x.index('total')+1])])
[e.quit() for e in A.values()]
rng=np.random.default_rng(1); W=rng.integers(0,len(P),(2000,len(P)))
for a,r in list(R.items())[1:]:
    r=np.array(r,float); o=[]
    for i in(0,3,6):
        b=r[W][:,:,i+1].sum(1)/r[W][:,:,i].sum(1); o.append('%.3f [%.3f, %.3f]'%(r[:,i+1].sum()/r[:,i].sum(),*np.percentile(b,[2.5,97.5])))
    print(f'{a:24s} in the one-thread tree: depth 1-3 {o[0]}  4-7 {o[1]}  8+ {o[2]}   positions at 8+ {r[:,6].mean():.0f} (one thread {r[:,8].mean():.0f})',flush=True)
