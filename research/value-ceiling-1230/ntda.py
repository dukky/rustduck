import subprocess,sys,math
P=[l.rstrip("\n").split(";") for l in open("/home/ubuntu/netgain/pos.txt")][5::60]; R={}
for o in sys.argv[2:]:
    p=subprocess.Popen(["./eng2"],stdin=-1,stdout=-1,text=True); kv=o.split(",")
    p.stdin.write("setoption name Hash value 16\n"+"".join("setoption name %s value %s\n"%tuple(x.split("=")) for x in kv)); N=[]
    for q in P:
        p.stdin.write(f"ucinewgame\nposition fen {q[4]}"+(f" moves {q[5]}" if q[5] else "")+f"\ngo depth {sys.argv[1]}\n"); p.stdin.flush(); n=1
        while not (l:=p.stdout.readline()).startswith("bestmove"):
            w=l.split()
            if "nodes" in w: n=int(w[w.index("nodes")+1])
        N.append(math.log(n))
    p.stdin.write("quit\n"); p.stdin.flush(); R[o]=N; d=[x-y for x,y in zip(N,R[sys.argv[2]])]; m=sum(d)/len(d); s=(sum((x-m)**2 for x in d)/len(d)/len(d))**.5
    print(o,len(P),f"nodes to depth: {100*(math.exp(m)-1):+.1f}% +-{196*s:.1f}",flush=True)
