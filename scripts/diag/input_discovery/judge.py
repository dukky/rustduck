"""judge.py ENGINE IN OUT PART PARTS NODES: scores of a UCI engine used as a black box.
IN: 'id;fen' a line. OUT: 'id;cp;bestmove;depth' (mates as +-(32000 - n)); resumes where it stopped."""
import subprocess, sys, os
eng, inp, out, part, parts, nodes = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5]), sys.argv[6]
done = sum(1 for _ in open(out)) if os.path.exists(out) else 0
p = subprocess.Popen([eng], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1 << 16)
def send(s): p.stdin.write(s + "\n"); p.stdin.flush()
def until(word):
    last = None
    for l in p.stdout:
        if " score " in l and "bound" not in l: last = l
        if l.startswith(word): return l, last
    raise SystemExit("engine died")
send("uci"); until("uciok")
send("setoption name Hash value 16\nsetoption name Threads value 1\nisready"); until("readyok")
with open(out, "a", buffering=1) as f:
    k = -1
    for i, line in enumerate(open(inp)):
        if i % parts != part: continue
        k += 1
        if k < done: continue
        n, fen = line.rstrip("\n").split(";")
        send(f"ucinewgame\nposition fen {fen}\ngo nodes {nodes}")
        b, info = until("bestmove")
        w = info.split() if info else []
        cp = 0; d = 0
        if w:
            j = w.index("score"); v = int(w[j + 2]); d = w[w.index("depth") + 1]
            cp = v if w[j + 1] == "cp" else (32000 - v if v > 0 else -32000 - v)
        f.write(f"{n};{cp};{b.split()[1]};{d}\n")
send("quit")
