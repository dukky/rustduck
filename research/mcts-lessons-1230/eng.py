# Minimal UCI driver. search(pos, nodes) -> (move, last exact score in cp, mate = +-30000, wdl expectation or None)
import subprocess
class Eng:
    def __init__(s, path, opts, env=None):
        import os
        s.p=subprocess.Popen([path],stdin=-1,stdout=-1,stderr=subprocess.DEVNULL,text=True,env={**os.environ,**(env or {})})
        for k,v in opts.items(): s.w(f'setoption name {k} value {v}')
        s.w('isready')
        while (l:=s.p.stdout.readline()).strip()!='readyok':
            if not l: raise SystemExit('engine died '+path)
            if 'rror' in l: raise SystemExit(path+' '+l)
    def w(s,l): s.p.stdin.write(l+'\n'); s.p.stdin.flush()
    def search(s,pos,nodes,new=True):
        if new: s.w('ucinewgame')
        s.w(f'position fen {pos}'); s.w(f'go nodes {nodes}'); sc=None; e=None
        while not (x:=s.p.stdout.readline()).startswith('bestmove'):
            if not x: raise SystemExit('engine died at '+pos)
            t=x.split()
            if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
                i=t.index('score'); v=int(t[i+2]); sc=v if t[i+1]=='cp' else (30000 if v>0 else -30000)
                if 'wdl' in t: i=t.index('wdl'); e=(int(t[i+1])+int(t[i+2])/2)/1000
        return x.split()[1],sc,e
