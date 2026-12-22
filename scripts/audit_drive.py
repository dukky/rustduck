"""audit_drive.py ENGINE EPD SEED N_OPENINGS PLIES MODE(nodes N | clock MS INC): self-play searches, then prints the audit counters."""
import subprocess,sys,random,time
eng,epd,seed,n,plies=sys.argv[1],sys.argv[2],int(sys.argv[3]),int(sys.argv[4]),int(sys.argv[5]); mode=sys.argv[6:]
L=open(epd).read().splitlines(); random.seed(seed); L=random.sample(L,n)
p=subprocess.Popen([eng],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
def w(s): p.stdin.write(s+"\n"); p.stdin.flush()
w("setoption name Hash value 16"); ns=0; maxd=[]
for l in L:
    f=" ".join(l.split()[:4])+" 0 1"; mv=[]; w("ucinewgame"); clk=[int(mode[1])]*2 if mode[0]=="clock" else None
    for i in range(plies):
        w(f"position fen {f}"+(" moves "+" ".join(mv) if mv else "")); t=time.time()
        w(f"go nodes {mode[1]}" if clk is None else f"go wtime {clk[0]} btime {clk[1]} winc {mode[2]} binc {mode[2]}")
        d=0
        while True:
            x=p.stdout.readline().split()
            if x[:2]==["info","depth"]: d=int(x[2]); last=x
            if x and x[0]=="bestmove": break
        ns+=1; maxd.append(d)
        if clk: s=(i+(f.split()[1]=="b"))%2; clk[s]=max(200,clk[s]-int((time.time()-t)*1000)+int(mode[2]))
        if len(x)<2 or x[1] in("0000","(none)"): break
        mv.append(x[1])
w("audit"); w("quit"); print("searches",ns,"mean depth",sum(maxd)/ns); print(p.stdout.read())
