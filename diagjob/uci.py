import subprocess,re
class E:
    def __init__(s,cmd,opts={}):
        s.p=subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True,bufsize=1)
        s.w('uci'); s.until('uciok')
        for k,v in opts.items(): s.w(f'setoption name {k} value {v}')
        s.ready()
    def w(s,x): s.p.stdin.write(x+'\n'); s.p.stdin.flush()
    def until(s,t):
        out=[]
        while True:
            l=s.p.stdout.readline()
            if not l: raise EOFError
            out.append(l.rstrip())
            if l.startswith(t): return out
    def ready(s): s.w('isready'); s.until('readyok')
    def new(s): s.w('ucinewgame'); s.ready()
    def go(s,fen,moves,go):
        s.w(f'position fen {fen}'+(' moves '+' '.join(moves) if moves else '')); s.w('go '+go)
        o=s.until('bestmove'); bm=o[-1].split()[1]; it=[]
        for l in o:
            m=re.search(r'\bdepth (\d+)',l); c=re.search(r'score (cp|mate) (-?\d+)',l); n=re.search(r'\bnodes (\d+)',l); p=re.search(r' pv (\S+)',l); w=re.search(r'wdl (\d+) (\d+) (\d+)',l); sd=re.search(r'seldepth (\d+)',l)
            if m and c and n:
                v=int(c[2]) if c[1]=='cp' else (30000 if int(c[2])>0 else -30000)
                it.append(dict(d=int(m[1]),s=v,n=int(n[1]),pv=p[1] if p else None,b='bound' in l,sd=int(sd[1]) if sd else 0,wdl=[int(w[i]) for i in (1,2,3)] if w else None))
        return bm,it
    def quit(s): s.w('quit'); s.p.wait()
