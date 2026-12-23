import subprocess
class E:
    def __init__(s,cmd,opts={}):
        s.p=subprocess.Popen([cmd],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
        s.w('uci'); s.until('uciok')
        for k,v in opts.items(): s.w(f'setoption name {k} value {v}')
        s.ready()
    def w(s,x): s.p.stdin.write(x+'\n'); s.p.stdin.flush()
    def until(s,t):
        out=[]
        while True:
            l=s.p.stdout.readline()
            if not l: raise SystemExit('engine died '+''.join(out[-5:]))
            out.append(l)
            if l.startswith(t): return out
    def ready(s): s.w('isready'); s.until('readyok')
    def new(s): s.w('ucinewgame'); s.ready()
    def go(s,pos,lim):
        s.w(pos); s.w('go '+lim); o=s.until('bestmove'); info=[]
        for l in o:
            t=l.split()
            if t[0]=='info' and 'score' in t and 'depth' in t:
                i=t.index('score'); v=int(t[i+2]); v = v if t[i+1]=='cp' else (30000-abs(v))*(1 if v>0 else -1)
                info.append(dict(depth=int(t[t.index('depth')+1]),score=v,nodes=int(t[t.index('nodes')+1]),pv=t[t.index('pv')+1:] if 'pv' in t else [],time=int(t[t.index('time')+1]) if 'time' in t else 0, bound='lowerbound' in t or 'upperbound' in t))
        return o[-1].split()[1],info
    def quit(s): s.w('quit'); s.p.wait()
