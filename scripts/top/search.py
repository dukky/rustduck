#!/usr/bin/env python3
"""Fixed-node searches of many positions by one engine, spread over the runner's cores and the job's shards.
search.py ENGINE_PATH NODES IN.jsonl.gz OUT.txt.gz [Name=Value ...]; IN lines: {"id", "fen", "mv": [uci...]}.
OUT lines: id, score (side to move, centipawns; mates +-(30000-n)), best move, depth, nodes. A new game before every position."""
import gzip, json, multiprocessing as mp, os, subprocess, sys, threading, time
path, nodes, src, dst = sys.argv[1:5]
opts = sys.argv[5:]
S, N = int(os.environ.get("SHARD", 0)), int(os.environ.get("SHARDS", 1))


def start():
    p = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, bufsize=1, errors="replace")
    for o in ["Threads=1", "Hash=64"] + opts:
        k, v = o.split("=")
        p.stdin.write(f"setoption name {k} value {v}\n")
    p.stdin.write("isready\n"); p.stdin.flush()
    while not p.stdout.readline().startswith("readyok"):
        pass
    return p


def one(p, t):
    p.stdin.write("ucinewgame\nposition fen " + t["fen"] + (" moves " + " ".join(t["mv"]) if t.get("mv") else "") + f"\ngo nodes {nodes}\n")
    p.stdin.flush()
    sc = d = n = None
    while True:
        l = p.stdout.readline()
        if not l:
            raise RuntimeError("engine ended")
        w = l.split()
        if l.startswith("info") and " score " in l and "upperbound" not in l and "lowerbound" not in l and " multipv 2" not in l:
            k = w.index("score"); v = int(w[k + 2])
            sc = v if w[k + 1] == "cp" else (30000 - v if v > 0 else -30000 - v)
            if "depth" in w: d = int(w[w.index("depth") + 1])
            if "nodes" in w: n = int(w[w.index("nodes") + 1])
        elif l.startswith("bestmove"):
            return f"{t['id']}\t{sc}\t{w[1] if len(w) > 1 else '-'}\t{d}\t{n}"


def work(q, r):
    p = start()
    for t in iter(q.get, None):
        for _ in range(3):
            w = threading.Timer(120, p.kill); w.start()  # an engine that never answers must not stop the job
            try:
                r.put(one(p, t)); break
            except (RuntimeError, BrokenPipeError):
                p.kill(); p = start()
            finally:
                w.cancel()
        else:
            r.put(f"{t['id']}\tNone\t-\tNone\tNone")
    p.kill()


if __name__ == "__main__":
    ts = [json.loads(l) for i, l in enumerate(gzip.open(src, "rt")) if i % N == S]
    q, r = mp.Queue(), mp.Queue()
    for t in ts: q.put(t)
    k = os.cpu_count()
    ps = [mp.Process(target=work, args=(q, r)) for _ in range(k)]
    for p in ps: q.put(None)
    for p in ps: p.start()
    t0 = time.time()
    with gzip.open(dst, "wt") as f:
        for i in range(len(ts)):
            f.write(r.get(timeout=1800) + "\n")
    print(f"{path} {nodes}: {len(ts)} positions in {time.time() - t0:.0f} s")
