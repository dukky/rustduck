"""Self-play like lmr_signals_play.py, counting builds: skip_play.py ENGINE OUT NODES 'ARGS' FIRST STEP MINUTES"""
import os,random,re,subprocess,sys,time
eng,out,nodes,args,first,step,minutes=sys.argv[1:8]; end=time.time()+60*float(minutes)
book=[" ".join(l.split()[:4])+" 0 1" for l in open(os.path.expanduser('~/rustduck-data/local-kit/UHO_Lichess_4852_v1.epd')) if l.strip()]
random.Random(20261225).shuffle(book)
class E:
    def __init__(s,f):
        s.p=subprocess.Popen([eng],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,env=dict(os.environ,SKIPCOUNT_OUT=f)); s.send(f"setoption name Hash value 64\nucinewgame\nskipcount {args}")
    def send(s,x): s.p.stdin.write(x+"\n"); s.p.stdin.flush()
    def go(s,pos):
        s.send(f"position {pos}\ngo nodes {nodes}"); sc=0
        while True:
            l=s.p.stdout.readline()
            if not l: raise RuntimeError(pos)
            if m:=re.search(r"score (\w+) (-?\d+)",l): sc=int(m[2]) if m[1]=="cp" else 30000
            if l.startswith("bestmove"): return l.split()[1],sc
g=int(first)
while time.time()<end:
    es=[E(f"{out}.{g}.{c}") for c in "wb"]; fen,mv,q,b=book[g],[],0,0; st=fen.split()[1]=="b"
    while len(mv)<160 and q<10 and b<4 and time.time()<end:
        m,sc=es[(len(mv)+st)%2].go("fen "+fen+(" moves "+" ".join(mv) if mv else ""))
        if m=="0000": break
        mv.append(m); q=q+1 if abs(sc)<=1 and len(mv)>40 else 0; b=b+1 if abs(sc)>700 else 0
    for e in es: e.send("quit"); e.p.wait()
    print(g,len(mv)," ".join(mv),flush=True); g+=int(step)
