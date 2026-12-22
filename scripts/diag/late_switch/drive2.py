"""Stage 2 of the late-switch study (STAGE2.md).
drive2.py <engine> <worker> <workers> <out.jsonl> <minutes> [max positions]"""
import json, os, random, subprocess, sys, time
eng_path, wk, wn, out, mins = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4], float(sys.argv[5])
cap = int(sys.argv[6]) if len(sys.argv) > 6 else 10**9
t0 = time.time()
here = os.path.dirname(os.path.abspath(__file__))
pos = [l.rstrip("\n").split("|") for l in open(here + "/stage2.txt")][wk::wn][:cap]
eng = subprocess.Popen([eng_path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
tf = out + ".task"
CK = (200000, 300000, 500000)
N = 500000
CLASSES = (0, 1, 2, 3, 6, 7, 8, 10, 11, 12, 13)

def batch(rows):
    """rows: (id, fen, nodes, prefix, mode) -> {id: (iters, counts, fired)}"""
    with open(tf, "w") as w:
        for i, fen, n, pre, mode in rows:
            w.write(f"{i}|{fen}||{n}|{pre}|{mode}\n")
    eng.stdin.write(f"probe {tf} 256\n"); eng.stdin.flush()
    res = {}
    while len(res) < len(rows):
        l = eng.stdout.readline()
        if not l: raise SystemExit("engine died")
        if l.count("|") < 4: continue
        a = l.rstrip("\n").split("|", 4)
        it = [(int(d), m, int(s), int(n)) for d, m, s, n in (x.split(",") for x in a[1].split())]
        res[a[0]] = (it, [tuple(map(int, x.split(","))) for x in a[2].split()], a[3])
    return res

def at(it, n):
    r = None
    for d, m, s, k in it:
        if k <= n: r = m
    return r

def brief(r, base):
    it, _, f = r
    return [[at(it, c) for c in CK], it != base, f, it[-1][0] if it else 0]

f = open(out, "w")
for k, fen in pos:
    if time.time() - t0 > mins * 60: break
    rng = random.Random(k)
    b = batch([("b", fen, N, N, "wbase")])["b"]
    if None in [at(b[0], c) for c in CK]: continue
    rows = []
    for w in range(3):
        for c in CLASSES:
            t = b[1][c][w]
            if t: rows.append((f"ev{c}.{w}.{rng.randrange(t)}", fen, N, N, None))
    rows = [(i, a, n, p, "wev " + i[2:].replace(".", " ")) for i, a, n, p, _ in rows]
    R = {i: brief(r, b[0]) for i, r in batch(rows).items()} if rows else {}
    rows = []
    for w in range(3):
        fired = [r[2].split(",") for i, r in R.items() if i.split(".")[1] == str(w) and r[2]]
        for j in range(4 if fired else 0):
            x = rng.choice(fired)
            rows.append((f"ct{w}.{j}", fen, N, N, f"near {rng.choice((15, 16))} {x[2]} {x[0]}"))
    rows += [(f"noise{s}", fen, N, 1, f"noise {s}") for s in range(1, 4)]
    rows += [(f"edge{s}", fen, N, 10**12, f"pol {3 << 15} 64 {s}") for s in range(1, 4)]
    rows += [(f"pc{s}", fen, N, 10**12, f"pol {1 << 7} 256 {s}") for s in (7, 8)]
    R.update({i: brief(r, b[0]) for i, r in batch(rows).items()})
    ms = [at(b[0], c) for c in CK]
    moves = {m for r in R.values() for m in r[0] if m} | set(ms)
    vals = {}
    if len(moves) > 1:
        vals = {i: r[0][-1][2] for i, r in batch([(m, fen, 1000000, 1, f"only {m}") for m in sorted(moves)]).items() if r[0]}
    f.write(json.dumps(dict(k=k, fen=fen, ms=ms, it=b[0], counts=b[1], vals=vals, R=R)) + "\n"); f.flush()
eng.stdin.close(); f.close(); os.path.exists(tf) and os.unlink(tf)
print(f"worker {wk}: {time.time() - t0:.0f} s")
