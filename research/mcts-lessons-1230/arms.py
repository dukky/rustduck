# arms.py time|run|judge : moves and scores of the arms at pos.txt (4,250 positions), 4 processes; blocks as in judge-check-1229
import sys,os,time,json
from multiprocessing import Pool
from eng import Eng
P=[l.rstrip('\n').split(';')[4] for l in open('pos.txt')][:4250]; BL=125; H=os.path.expanduser('~/ml/')
MENV=dict(MCTS_NET=H+'policy.mcn',MCTS_VNET=H+'K186.bin',MCTS_QMODE='1',MCTS_ROOTPUCT='1',MCTS_NRESOLVE='1',MCTS_NNUE_SCALE='297',MCTS_VSPREAD='1.0',MCTS_VREF='0.25',MCTS_PTEMP='1.2',MCTS_XCLIP='10',MCTS_EARLYSTOP='0',MCTS_OVERHEAD='0')
class E2(Eng):
    def go(s,pos,cmd):
        s.w('ucinewgame'); s.w(f'position fen {pos}'); s.w('isready')
        while s.p.stdout.readline().strip()!='readyok': pass
        t=time.time(); s.w('go '+cmd); sc=None; n=0
        while not (x:=s.p.stdout.readline()).startswith('bestmove'):
            if not x: raise SystemExit('died at '+pos)
            t_=x.split()
            if 'score' in t_ and 'lowerbound' not in t_ and 'upperbound' not in t_:
                i=t_.index('score'); v=int(t_[i+2]); sc=v if t_[i+1]=='cp' else (30000 if v>0 else -30000)
                if 'nodes' in t_: n=int(t_[t_.index('nodes')+1])
        return x.split()[1],sc,n,time.time()-t
def eng(a): return E2(H+'bin/mcts',{},MENV) if a[0]=='m' else E2(H+'bin/74346e25',{'Hash':32})
def job(j):
    a,cmd,s,e=j; f=f'out/{a}.{s}'
    if os.path.exists(f): return
    g=eng(a); r=[]
    for i in range(s,min(e,len(P))):
        m,sc,n,t=g.go(P[i],cmd); r.append(f'{i} {m} {sc} {n} {t:.5f}\n')
    g.w('quit'); open(f+'t','w').writelines(r); os.rename(f+'t',f)
def jud(j):
    n,b,nodes,o,todo,s=j; f=f'jud/{n}.{s}'
    if os.path.exists(f): return
    g=Eng(H+'bin/'+b,o); r=[]
    for i,m in todo:
        _,sc,_=g.search(P[i]+(' ' if ' moves ' in P[i] else ' moves ')+m,nodes); r.append(f'{i} {m} {"nan" if sc is None else -sc}\n')
    g.w('quit'); open(f+'t','w').writelines(r); os.rename(f+'t',f)
if __name__=='__main__':
    os.makedirs('out',exist_ok=True); os.makedirs('jud',exist_ok=True)
    if sys.argv[1]=='time':
        # mean time a move of main, four at a time, every 17th position
        with Pool(4) as p: p.map(job,[(f'r{k}t{q}',f'nodes {k}',s,s+63) for k in (5000,10000,100000) for q,s in enumerate(range(0,4250,1060))],1)
        T={}
        for k in (5000,10000,100000):
            v=[float(l.split()[4]) for q,s in enumerate(range(0,4250,1060)) for l in open(f'out/r{k}t{q}.{s}')]; T[k]=sum(v)/len(v)*1000
        json.dump(T,open('time.json','w')); print(T)
    if sys.argv[1]=='run':
        T={int(k):v for k,v in json.load(open('time.json')).items()}
        A=[('r5000','nodes 5000'),('r10000','nodes 10000')]+[(f'm{k}',f'movetime {round(T[k])}') for k in (5000,10000,100000)]
        print(A)
        with Pool(4) as p: p.map(job,[(a,c,s,s+BL) for s in range(0,4250,BL) for a,c in A],1)
        for a,_ in A:
            v=[l.split() for s in range(0,4250,BL) for l in open(f'out/{a}.{s}')]; print(a,'positions',sum(int(x[3]) for x in v)/len(v),'ms',1000*sum(float(x[4]) for x in v)/len(v))
    if sys.argv[1]=='judge':
        have={n:set() for n in 'AS'}
        for l in open('have.txt'): n,i,m=l.split(); have[n].add((int(i),m))
        want=set()
        for l in open('main.txt'): i,m,_=l.split(); want.add((int(i),m))
        for s in range(0,4250,BL):
            for l in open(f'out/m100000.{s}'): i,m,*_=l.split(); want.add((int(i),m))
        J=[]
        for n,b,nodes,o in (('A','74346e25',1000000,{'Hash':64}),('S','sf19',300000,{'Hash':64})):
            t=sorted(x for x in want if x not in have[n]); print(n,len(t)); J+=[(n,b,nodes,o,t[k:k+60],k) for k in range(0,len(t),60)]
        with Pool(4) as p: p.map(jud,J,1)
    print('done',sys.argv[1],flush=True)
