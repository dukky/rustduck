# Fresh 5,000-node and deep searches of the query positions: deep.py <engine> <fens> <out> <step> <nodes> <workers> Printed scores are net units over 2 (NNUE_EVAL_DIV), so they are doubled.
import subprocess, sys, re, threading
eng, fens, out, step, nodes, w = sys.argv[1], open(sys.argv[2]).read().split("\n"), sys.argv[3], int(sys.argv[4]), sys.argv[5], int(sys.argv[6])
idx = list(range(0, len(fens), step)); lock = threading.Lock(); f = open(out, "w")
def work(k):
    p = subprocess.Popen([eng], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
    p.stdin.write("setoption name Hash value 32\n")
    ev = {int(l.split()[0]): l.split()[1] for l in open(out + ".eval")}
    for i in idx[k::w]:
        r = []
        for n in ("5000", nodes):
            p.stdin.write(f"ucinewgame\nposition fen {fens[i]}\ngo nodes {n}\n"); sc = None
            while True:
                l = p.stdout.readline()
                if l.startswith("bestmove"): break
                m = re.search(r"score (cp|mate) (-?\d+)", l)
                if m: sc = 2 * int(m[2]) if m[1] == "cp" else (3000 if int(m[2]) > 0 else -3000)
            r.append(sc)
        if None not in r:
            with lock: f.write(f"{i} {ev[i]} {r[0]} {r[1]}\n"); f.flush()
    p.stdin.write("quit\n")
ts = [threading.Thread(target=work, args=(k,)) for k in range(w)]
[t.start() for t in ts]; [t.join() for t in ts]
