#!/usr/bin/env python3
"""Raw static evaluations, side to move, one a line: static.py FENS OUTDIR ENGINE ... ("-": none)."""
import multiprocessing as mp, os, subprocess, sys, time
from forms import FORM
def run(a):
    e, fens = a
    key, view, end = FORM[e]
    p = subprocess.Popen(["eng/" + e], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, bufsize=1 << 16, errors="replace")
    p.stdin.write("uci\nsetoption name Hash value 1\nisready\nposition startpos\ngo depth 1\n"); p.stdin.flush()
    while True:  # a search last: whatever was still to be printed is out before its answer
        l = p.stdout.readline(); assert l, e
        if l.startswith("bestmove"): break
    out = []
    for i in range(0, len(fens), 10):
        ch = fens[i:i + 10]
        for f in ch:
            b = " ".join(f.split()[:4]) + " 0 1"
            p.stdin.write(f"evalfen {b}\n" if e.startswith("rd") else f"position fen {b}\neval\n")
        p.stdin.flush()
        for f in ch:
            v = None
            while True:
                l = p.stdout.readline(); assert l, (e, f)
                if v is None and l.startswith(key):
                    for t in l[len(key):].split():
                        try: v = float(t); break
                        except ValueError: pass
                if l.startswith(end) and (end or v is not None): break
            out.append("-" if v is None else repr(-v if view == "w" and f.split()[1] == "b" else v))
    p.kill(); return out
if __name__ == "__main__":
    fens = open(sys.argv[1]).read().splitlines(); d = sys.argv[2]; os.makedirs(d, exist_ok=True); k = int(os.environ.get("K", 4))
    for e in sys.argv[3:]:
        if os.path.exists(f"{d}/{e}"): continue
        t = time.time()
        with mp.Pool(k) as pool: r = sum(pool.map(run, [(e, fens[len(fens) * i // k:len(fens) * (i + 1) // k]) for i in range(k)], chunksize=1), [])
        open(f"{d}/{e}", "w").write("\n".join(r) + "\n"); print(e, len(r), r.count("-"), f"{(time.time() - t) * 1000 * k / len(r):.3f} ms each", flush=True)
