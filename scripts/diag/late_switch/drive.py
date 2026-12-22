"""Late-switch study: for each position run the census, value searches, noise controls, single
events and class policies (src/probe.rs), one engine process per worker.
drive.py <engine> <worker> <workers> <out.jsonl> <minutes> [max positions]"""
import json, os, random, subprocess, sys, time
eng_path, wk, wn, out, mins = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4], float(sys.argv[5])
cap = int(sys.argv[6]) if len(sys.argv) > 6 else 10**9
t0 = time.time()
here = os.path.dirname(os.path.abspath(__file__))
pos = [l.rstrip("\n").split("|") for l in open(here + "/dev.txt")][wk::wn][:cap]
eng = subprocess.Popen([eng_path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
tf = out + ".task"
CK = (100000, 150000, 200000)

def batch(rows):
    """rows: (id, fen, nodes, prefix, mode) -> {id: (iters, counts, fired)}"""
    with open(tf, "w") as w:
        for i, fen, n, pre, mode in rows:
            w.write(f"{i}|{fen}||{n}|{pre}|{mode}\n")
    eng.stdin.write(f"probe {tf} 64\n"); eng.stdin.flush()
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
    it = batch([("c", fen, 2000000, 1, "base")])["c"][0]
    ms = {g: at(it, g) for g in (50000, 100000, 150000, 200000, 300000, 500000, 1000000, 2000000)}
    if None in ms.values(): continue
    deep = ms[2000000]; st = None
    for d, m, s, n in it:
        if m != deep: st = None
        elif st is None: st = n
    kind = "late" if ms[100000] != deep and 100000 < st <= 500000 else "stable" if len(set(ms.values())) == 1 else "other"
    b = batch([("b", fen, 200000, 80000, "base")])["b"]
    assert [x for x in it if x[3] <= 200000] == b[0], k
    rows = [(f"noise{s}", fen, 200000, 1, f"noise {s}") for s in range(1, 13)]
    rows += [(f"pol{c}", fen, 200000, 10**12, f"pol {1 << c} 256 7") for c in range(15)]
    rows += [(f"edge{s}", fen, 200000, 10**12, f"pol {3 << 15} 64 {s}") for s in (1, 2, 3)]
    if kind == "late" or (kind == "stable" and int(k[1:]) % 2 == 0):
        for cl in range(18):
            for bk in range(3):
                t = b[1][cl][bk]
                r = (2 if kind == "late" else 1) * (2 if cl >= 15 else 1)
                for o in rng.sample(range(t), min(r, t)):
                    rows.append((f"ev{cl}.{bk}.{o}", fen, 200000, 80000, f"ev {cl} {bk} {o}"))
    R = {i: brief(r, b[0]) for i, r in batch(rows).items()}
    moves = {m for r in R.values() for m in r[0] if m} | {ms[c] for c in CK} | {deep}
    vals = {}
    if len(moves) > 1:
        vals = {i: r[0][-1][2] for i, r in batch([(m, fen, 1000000, 1, f"only {m}") for m in sorted(moves)]).items() if r[0]}
    f.write(json.dumps(dict(k=k, fen=fen, kind=kind, st=st, ms=[ms[g] for g in sorted(ms)], it=it, counts=b[1], bd=b[0][-1][0], vals=vals, R=R)) + "\n"); f.flush()
eng.stdin.close(); f.close(); os.unlink(tf)
print(f"worker {wk}: {time.time() - t0:.0f} s")
