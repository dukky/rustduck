import subprocess
class E:
    def __init__(s,hash=8):
        s.p=subprocess.Popen(['nice','./rd'],stdin=-1,stdout=-1,text=True); s.w(f'setoption name Hash value {hash}'); s.opt={}
    def w(s,x): s.p.stdin.write(x+'\n'); s.p.stdin.flush()
    def set(s,o):
        for k in ('RfpOff','RuleNode','RuleLmr','RuleExt'):
            v=o.get(k,'0' if k=='RfpOff' else 'none')
            if s.opt.get(k)!=v: s.w(f'setoption name {k} value {v}'); s.opt[k]=v
    def go(s,pos,n):
        s.w(f'ucinewgame\nposition {pos}\ngo nodes {n}'); c=None
        while not (l:=s.p.stdout.readline()).startswith('bestmove'):
            if not l: raise RuntimeError('engine died '+str(s.opt))
            t=l.split()
            if 'score' in t and 'lowerbound' not in t and 'upperbound' not in t:
                i=t.index('score'); c=int(t[i+2]) if t[i+1]=='cp' else (30000 if int(t[i+2])>0 else -30000)
        return l.split()[1],c
    def legal(s,pos):
        s.w(f'position {pos}\ndivide 1\nisready'); r=[]
        while not (l:=s.p.stdout.readline()).startswith('readyok'):
            m=(l.split() or [''])[0].rstrip(':')
            if 4<=len(m)<=5 and m[0] in 'abcdefgh' and m[1] in '12345678' and m[2] in 'abcdefgh': r.append(m)
        return r
