# usage: judge.py results.jsonl[...] ; fills cache judge.jsonl with SF expected score of every move played, 1M nodes each
import sys,json,os
from lib import Eng
J="judge.jsonl"; have=set()
if os.path.exists(J):
    for l in open(J): d=json.loads(l); have.add((d["i"],d["m"]))
P={}; 
for fn in ("pos.jsonl","pos2.jsonl"):
    if os.path.exists(fn):
        for l in open(fn): d=json.loads(l); P[d["i"]]=d["pos"]
need={}
for fn in sys.argv[1:]:
    for l in open(fn):
        d=json.loads(l); need.setdefault(d["i"],set()).add(d["m"])
e=Eng("/opt/homebrew/bin/stockfish",opts={"UCI_ShowWDL":"true"},hash=64); out=open(J,"a"); n=0
for i,ms in need.items():
    done={m for k,m in have if k==i}
    if len(ms|done)<2: continue      # no disagreement: no judge needed
    for m in sorted(ms-done):
        e.send("ucinewgame"); e.send("position "+P[i]); e.send(f"go nodes 300000 searchmoves {m}"); r={}
        for l in e.p.stdout:
            f=l.split()
            if f[:1]==["info"] and "wdl" in f and "lowerbound" not in f and "upperbound" not in f:
                k=f.index("wdl"); w,dr,lo=map(int,f[k+1:k+4]); q=f.index("score"); sc=int(f[q+2])
                if f[q+1]=="mate": sc=2000 if sc>0 else -2000
                r=dict(e=(w+dr/2)/1000,cp=max(-1000,min(1000,sc)))
            elif f[:1]==["bestmove"]: break
        out.write(json.dumps(dict(i=i,m=m,**r))+"\n"); out.flush(); n+=1
e.close(); print("judged",n)
