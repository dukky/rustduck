# quality.py ENGINE FENS NODES JUDGE PROCS NAME=Opt:val,... : the move at NODES nodes against main's (first arm), both moves judged by JUDGE nodes of our own engine
import subprocess, sys, math, random
from concurrent.futures import ThreadPoolExecutor
eng, fens, nodes, judge, procs = sys.argv[1], [l.strip() for l in open(sys.argv[2])], sys.argv[3], sys.argv[4], int(sys.argv[5])
def run(opts, jobs):  # jobs: list of (fen, go)
    c = "setoption name Hash value 32\n" + "".join("setoption name %s value %s\n" % tuple(x.split(':')) for x in opts.split(',') if x)
    for f, g in jobs: c += "ucinewgame\nposition fen %s\n%s\n" % (f, g)
    out, last, res = subprocess.run([eng], input=c + "quit\n", capture_output=True, text=True).stdout.splitlines(), 0, []
    for l in out:
        if l.startswith("info depth") and " score " in l:
            w = l.split(); i = w.index("score"); last = int(w[i + 2]) if w[i + 1] == "cp" else (30000 if int(w[i + 2]) > 0 else -30000)
        if l.startswith("bestmove"): res.append((l.split()[1], last))
    return res
def many(opts, jobs):
    n = max(1, math.ceil(len(jobs) / (procs * 4))); parts = [jobs[i:i + n] for i in range(0, len(jobs), n)]
    with ThreadPoolExecutor(procs) as p: return [x for r in p.map(lambda j: run(opts, j), parts) for x in r]
es = lambda v: 100 / (1 + math.exp(-max(-5000, min(5000, v)) / 180))
base = None; memo = {}
for a in sys.argv[6:]:
    name, _, o = a.partition('='); mv = [m for m, _ in many(o, [(f, "go nodes " + nodes) for f in fens])]
    if base is None: base = mv; continue
    need = sorted({(f, m) for f, x, y in zip(fens, base, mv) if x != y for m in (x, y)} - set(memo))
    for k, (_, v) in zip(need, many("", [(f, "go nodes %s searchmoves %s" % (judge, m)) for f, m in need])): memo[k] = es(v)
    d = [0 if x == y else memo[f, y] - memo[f, x] for f, x, y in zip(fens, base, mv)]
    r = random.Random(1); n = len(d); z = sorted(sum(r.choice(d) for _ in d) / n for _ in range(1000))
    print("%-10s other move %4.1f%%, gain a move in hundredths of a point %+.3f [%+.3f, %+.3f]" % (name, 100 * sum(x != y for x, y in zip(base, mv)) / n, sum(d) / n, z[25], z[974]), flush=True)
