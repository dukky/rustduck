import subprocess,os
import os; A=os.path.expanduser("~")+"/rustduck-data/rescore-1226/an/"
p=subprocess.Popen(["stockfish"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
o=open("SFint.txt","w")
for f in "pool8 ci9 d20 g19 lc0 mar".split():
    for l in open(A+f"big-{f}.fen"):
        t=l.rstrip("\n").split("\t"); p.stdin.write(f"position fen {t[1]}\neval\n"); v="nan"
        while 1:
            x=p.stdout.readline()
            if x.startswith("NNUE evaluation") and "internal" in x: v=str(int(x.split()[2])*(1 if t[1].split()[1]=="w" else -1))
            if x.startswith("Final evaluation"): break
        o.write(f"{f} {t[0]} {v}\n")
