import subprocess,re
class E:
    def __init__(s,path,hash=64,opts=()):
        s.p=subprocess.Popen([path],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True,bufsize=1)
        s.w('uci');s.until('uciok');s.w(f'setoption name Hash value {hash}');s.w('setoption name Threads value 1')
        for k,v in opts:s.w(f'setoption name {k} value {v}')
        s.ready()
    def w(s,x):s.p.stdin.write(x+'\n');s.p.stdin.flush()
    def until(s,k):
        o=[]
        while True:
            l=s.p.stdout.readline()
            if not l:raise RuntimeError('eof '+repr(o[-3:]))
            o.append(l.strip())
            if l.startswith(k):return o
    def ready(s):s.w('isready');return s.until('readyok')
    def go(s,fen,lim,new=True,moves=''):
        if new:s.w('ucinewgame');s.ready()
        s.w(f'position fen {fen}'+(f' moves {moves}' if moves else ''));s.w('go '+lim)
        return s.until('bestmove')
    def close(s):
        s.w('quit');s.p.wait(5)
def its(o):
    d={}
    for l in o:
        if ' currmove' in l or 'bound' in l: continue
        m=re.search(r'\bdepth (\d+)',l);n=re.search(r'\bnodes (\d+)',l)
        if m and n:d[int(m[1])]=int(n[1])
    return d
