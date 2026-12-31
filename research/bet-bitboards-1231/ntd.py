# ntd.py ENGINE FENS DEPTH NAME=Opt:val,... : nodes to DEPTH for each set of options on the same positions; ratios against the first
import subprocess, sys, math, random
eng, fens, depth = sys.argv[1], [l.strip() for l in open(sys.argv[2])], sys.argv[3]
res = {}
for a in sys.argv[4:]:
    name, _, o = a.partition('=')
    c = "setoption name Hash value 64\n" + "".join("setoption name %s value %s\n" % tuple(x.split(':')) for x in o.split(',') if x)
    for f in fens: c += "ucinewgame\nposition fen %s\ngo depth %s\n" % (f, depth)
    out = subprocess.run([eng], input=c + "quit\n", capture_output=True, text=True).stdout.splitlines()
    n = []; last = 0
    for l in out:
        if l.startswith("info depth"): last = int(l.split(" nodes ")[1].split()[0])
        if l.startswith("bestmove"): n.append(last)
    res[name] = n
    b = res[sys.argv[4].partition('=')[0]]; d = [math.log(x / y) for x, y in zip(n, b)]
    r = random.Random(1); z = sorted(sum(r.choice(d) for _ in d) / len(d) for _ in range(1000))
    print("%-12s nodes %d  geometric ratio %+.1f%% [%+.1f, %+.1f]" % (name, sum(n), *[100 * (math.exp(v) - 1) for v in (sum(d) / len(d), z[25], z[974])]), flush=True)
