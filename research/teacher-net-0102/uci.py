"""uci.py ENGINE THREADS OUT NODES[,NODES...] SET...: score (cp, White's view) of every position of B-SET.fen after `go nodes N`, a fresh hash each time. Resumes."""
import subprocess,sys,threading,os
A=sys.argv[0].rsplit('/',1)[0]+'/B/'   # the B-*.fen of the study of 26 December
eng,th,out,nodes=sys.argv[1],int(sys.argv[2]),sys.argv[3],[int(x) for x in sys.argv[4].split(",")]
by={f:[l.rstrip("\n").split("\t") for l in open(A+f"B-{f}.fen")] for f in sys.argv[5:]}
jobs=[j for _,j in sorted(((k/len(v),(f,*x)) for f,v in by.items() for k,x in enumerate(v)),key=lambda x:x[0])]
done={tuple(l.split()[:2]) for l in open(out)} if os.path.exists(out) else set()
o=open(out,"a"); lock=threading.Lock(); it=iter(jobs)
def w():
    p=subprocess.Popen(["nice","-n","10",eng],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
    p.stdin.write("setoption name Hash value 16\n")
    while 1:
        with lock: j=next(it,None)
        if j is None: break
        f,i,fen=j
        if (f,i) in done: continue
        sg=-1 if fen.split()[1]=="b" else 1; r=[]
        for n in nodes:
            p.stdin.write(f"ucinewgame\nposition fen {fen}\ngo nodes {n}\n"); s=None
            while 1:
                l=p.stdout.readline()
                if not l: raise SystemExit("engine died "+fen)
                t=l.split()
                if "score" in t and "lowerbound" not in t and "upperbound" not in t: k=t.index("score"); s=(int(t[k+2]) if t[k+1]=="cp" else 30000*(1 if int(t[k+2])>0 else -1))
                if t[:1]==["bestmove"]: break
            r.append("nan" if s is None else str(sg*s))
        with lock: o.write(" ".join([f,i,*r])+"\n"); o.flush()
ts=[threading.Thread(target=w) for _ in range(th)]; [t.start() for t in ts]; [t.join() for t in ts]; print("DONE",out)
