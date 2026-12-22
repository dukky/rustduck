import subprocess, os
class Eng:
    def __init__(s, binary, opts={}, env=None, hash=64):
        s.p=subprocess.Popen([binary],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1,env={**os.environ,**(env or {})})
        s.name=binary
        s.send(f"setoption name Hash value {hash}")
        s.send("setoption name Threads value 1")
        for k,v in opts.items(): s.send(f"setoption name {k} value {v}")
        s.send("isready"); s.wait("readyok")
    def send(s,c): s.p.stdin.write(c+"\n"); s.p.stdin.flush()
    def wait(s,pre):
        for l in s.p.stdout:
            if l.startswith(pre): return l
        raise RuntimeError("closed")
    def go(s,pos,limit,new=True,extra=""):
        if new: s.send("ucinewgame")
        s.send("position "+pos); s.send("go "+limit+(" "+extra if extra else ""))
        r={}
        for l in s.p.stdout:
            f=l.split()
            if f[:2]==["info","depth"] and "score" in f and "pv" in f:
                i=f.index("score"); sc=int(f[i+2]); 
                if f[i+1]=="mate": sc=(30000-abs(sc))*(1 if sc>0 else -1)
                r=dict(depth=int(f[2]),score=sc,nodes=int(f[f.index("nodes")+1]),pv=f[f.index("pv")+1])
            elif f[:2]==["info","nodes"]: r["total"]=int(f[2])
            elif f and f[0]=="bestmove":
                r["move"]=f[1]; r.setdefault("total",r.get("nodes",0)); return r
        raise RuntimeError("closed")
    def close(s):
        try: s.send("quit")
        except Exception: pass
        s.p.wait(20)
