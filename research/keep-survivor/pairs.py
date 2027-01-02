# pairs.py A B [rounds] : time a node, A against B, on pos200 in turn, 300,000 nodes, 2 workers; order reversed each time
import subprocess,sys,time,random,math
from threading import Thread
P=open('pos200.txt').read().split('\n')[:200]; R=[]
def eng(b):
    p=subprocess.Popen(['./'+b],stdin=-1,stdout=-1,text=True); p.stdin.write('setoption name Hash value 64\n'); p.stdin.flush(); return p
def go(p,q):
    p.stdin.write('ucinewgame\nisready\n'); p.stdin.flush()
    while p.stdout.readline().strip()!='readyok': pass
    p.stdin.write(f'position fen {q}\ngo nodes 300000\n'); p.stdin.flush(); t=time.perf_counter()
    while not p.stdout.readline().startswith('bestmove'): pass
    return time.perf_counter()-t
def run(w):
    A,B=eng(sys.argv[1]),eng(sys.argv[2])
    for r in range(int(sys.argv[3]) if len(sys.argv)>3 else 1):
        for i in range(w,200,2):
            # A B B A : drift of the machine falls out
            f=(A,B) if (i//2+r)%2 else (B,A); t={A:0,B:0}
            for p in (*f,*f[::-1]): t[p]+=go(p,P[i])
            R.append(math.log(t[A]/t[B]))
    for p in(A,B): p.stdin.write('quit\n'); p.stdin.flush()
T=[Thread(target=run,args=(w,)) for w in(0,1)]; [t.start() for t in T]; [t.join() for t in T]
R.sort(); n=len(R); S=R[n//10:n-n//10]; f=lambda x:100*(math.exp(x)-1)
B=sorted((lambda z:sum(z[n//10:n-n//10])/(n-2*(n//10)))(sorted(random.choices(R,k=n))) for _ in range(1000))
print(f'{sys.argv[1]} against {sys.argv[2]}: {f(sum(S)/len(S)):+.2f}% [{f(B[25]):+.2f}, {f(B[974]):+.2f}] time, {n} pairs',flush=True)
