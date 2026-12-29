# run.py arms|judge  FIRST LAST : every arm (arms.txt: name binary nodes env/options...) at positions FIRST..LAST-1 of pos.txt, 4 processes,
# in blocks of 250 so that all arms advance together; finished blocks are skipped. judge: every move chosen by any arm where they differ.
import sys,os,time
from multiprocessing import Pool
from eng import Eng
what,a,b=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]); BL=250
POS=[l.rstrip('\n').split(';')[4] for l in open('pos.txt')]
ARMS=[l.split() for l in open('arms.txt') if l.strip() and l[0]!='#']
JUD=[l.split() for l in open('judges.txt') if l.strip() and l[0]!='#']
def split(x):
    o={'Hash':'32'}; env={}
    for t in x:
        k,v=t.split('=',1)
        if k.startswith('$'): env[k[1:]]=v
        else: o[k.replace('_',' ')]=v
    return o,env
def arm(j):
    (n,binp,nodes,*x),s=j; f=f'out/{n}.{s}'
    if os.path.exists(f): return
    o,env=split(x); e=Eng('bin/'+binp,o,env); r=[]
    for i in range(s,min(s+BL,b)): m,sc,_=e.search(POS[i],nodes); r.append(f'{i} {m} {sc}\n')
    e.w('quit'); open(f+'t','w').writelines(r); os.rename(f+'t',f)
def judge(j):
    (n,binp,nodes,*x),s=j; f=f'jud/{n}.{s}'; C={}; have=set()
    for A in ARMS:
        if os.path.exists(f'out/{A[0]}.{s}'):
            for l in open(f'out/{A[0]}.{s}'): i,m,_=l.split(); C.setdefault(int(i),set()).add(m)
    if os.path.exists(f): have={tuple(l.split()[:2]) for l in open(f)}
    todo=[(i,m) for i in sorted(C) if len(C[i])>1 for m in sorted(C[i]) if (str(i),m) not in have]
    if not todo: return
    o,env=split(x); e=Eng('bin/'+binp,o,env); r=[]
    for i,m in todo:
        p=POS[i]+(' ' if ' moves ' in POS[i] else ' moves ')+m; _,sc,w=e.search(p,nodes)
        r.append(f'{i} {m} {"nan" if sc is None else -sc} {"nan" if w is None else round(1-w,4)}\n')
    e.w('quit'); open(f,'a').writelines(r)
if __name__=='__main__':
    os.makedirs('out',exist_ok=True); os.makedirs('jud',exist_ok=True); T=time.time()
    fn,L=(arm,ARMS) if what=='arms' else (judge,JUD)
    J=[(A,s) for s in range(a,b,BL) for A in L]
    with Pool(4) as p:
        for k,_ in enumerate(p.imap_unordered(fn,J,1)):
            if k%50==0: print(what,k,len(J),round(time.time()-T),flush=True)
    print(what,'done',round(time.time()-T),flush=True)
