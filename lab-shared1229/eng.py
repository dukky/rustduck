import subprocess,os,itertools
PIN=itertools.count()
class Eng:
    def __init__(s,path,opts=()):
        pin=['taskset','-c',str(next(PIN)%8)] if os.environ.get('PIN') else []
        s.p=subprocess.Popen(pin+[path],stdin=-1,stdout=-1,text=True)
        for k,v in opts: s.w(f'setoption name {k} value {v}')
    def w(s,x): s.p.stdin.write(x+'\n'); s.p.stdin.flush()
    def new(s): s.w('ucinewgame'); s.w('isready'); s.until('readyok')
    def until(s,t):
        while True:
            l=s.p.stdout.readline()
            if not l: raise RuntimeError('engine died')
            if l.startswith(t): return l
    def go(s,pos,lim):
        s.w('position '+pos); s.w('go '+lim); sc=0; n=t=d=0
        while True:
            l=s.p.stdout.readline()
            if not l: raise RuntimeError('engine died')
            x=l.split()
            if x and x[0]=='bestmove': return x[1],sc,n,t,d
            if 'score' in x and 'lowerbound' not in x and 'upperbound' not in x:
                i=x.index('score'); sc=int(x[i+2]) if x[i+1]=='cp' else (30000 if int(x[i+2])>0 else -30000)
            if 'nodes' in x: n=int(x[x.index('nodes')+1])
            if 'time' in x: t=int(x[x.index('time')+1])
            if 'depth' in x: d=int(x[x.index('depth')+1])
    def quit(s): s.w('quit'); s.p.wait()
def pool(work,n,make):
    """run work items on n engines, in item order; yields results in order"""
    import threading,queue
    q=queue.Queue(); [q.put(x) for x in enumerate(work)]; R=[None]*len(work); err=[]
    def f():
        try:
            e=make()
            while True:
                try: i,x=q.get_nowait()
                except queue.Empty: break
                R[i]=x[1](e)
            e.quit()
        except Exception as ex: err.append(ex)
    T=[threading.Thread(target=f) for _ in range(n)]; [t.start() for t in T]; [t.join() for t in T]
    if err: raise err[0]
    return R
