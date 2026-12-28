import subprocess,os
class Eng:
    def __init__(s,b,hash=16):
        s.p=subprocess.Popen([b],stdin=-1,stdout=-1,text=True,bufsize=1<<16); s.w(f'setoption name Hash value {hash}')
    def w(s,l): s.p.stdin.write(l+'\n'); s.p.stdin.flush()
    def go(s,pos,n,extra='',new=False,log=False):
        'best move, score for the side to move (cp; mates as +-3000), [depth score move] log'
        if new: s.w('ucinewgame')
        s.w(pos); s.w(f'go nodes {n}{extra}'); sc=None; L=[]
        while True:
            l=s.p.stdout.readline()
            if not l: raise SystemExit('engine died: '+pos)
            if l.startswith('bestmove'): return l.split()[1],sc,L
            t=l.split()
            if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
                i=t.index('score'); x=int(t[i+2]); sc=x if t[i+1]=='cp' else (3000 if x>0 else -3000); sc=max(-3000,min(3000,sc))
                if 'pv' in t: L.append((int(t[t.index('depth')+1]),sc,t[t.index('pv')+1]))
    def until(s,cmd,end):
        s.w(cmd)
        while end not in s.p.stdout.readline(): pass
    def quit(s): s.w('quit'); s.p.wait()
def lines(book,skip=()):
    return [l.split(';')[0].strip() for l in open(book) if l.strip()]
