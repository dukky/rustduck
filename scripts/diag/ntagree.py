"""Does a relabelled search agree more often with a much deeper search of main? One process.
ntagree.py ENGINE OUT SEED SECONDS PLAN   (PLAN: json {"rates": [16], "ref": nodes, "nodes": n, "variants": {name: [all, cut]}})
Positions: own self-play (datagen, 2k nodes a move), up to 4 quiet ones a game, |score| <= 300."""
import json, random, subprocess, sys, time
eng, out, seed, secs, plan = sys.argv[1], sys.argv[2], int(sys.argv[3]), float(sys.argv[4]), json.load(open(sys.argv[5]))
t0 = time.time(); rnd = random.Random(seed)
def games(batch):
    f = f"{out}.dg"
    subprocess.run([eng], input=f"datagen {f} 40 2000 1 {seed} {batch * 40}\nquit\n", text=True, capture_output=True)
    gs, last = [[]], 0
    for l in open(f):
        p = l.split(" | "); n = int(p[0].split()[5])
        if n < last: gs.append([])
        last = n
        if abs(int(p[1])) <= 300: gs[-1].append(p[0])
    return [g for g in gs if g]
e = subprocess.Popen([eng], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
w = lambda s: e.stdin.write(s + "\n")
w("setoption name Hash value 32"); w("ntrates " + " ".join(map(str, plan["rates"])))
def search(fen, a, c, n):
    w(f"setoption name NodeTypeTtAll value {a}"); w(f"setoption name NodeTypeTtCut value {c}")
    w("ucinewgame"); w("position fen " + fen); w(f"go nodes {n}")
    sc = d = None
    for l in e.stdout:
        t = l.split()
        if t and t[0] == "bestmove": return [t[1], sc, d]
        if "score" in t:
            i = t.index("score"); sc = int(t[i + 2]) if t[i + 1] == "cp" else (30000 if int(t[i + 2]) > 0 else -30000)
            d = int(t[t.index("depth") + 1])
stat = {k: [0] * 64 for k in plan["variants"]}; b = 0
with open(out, "w") as o:
    while time.time() - t0 < secs:
        G = games(b)
        P = [(f"{seed}-{b}-{i}", x) for i, g in enumerate(G) for x in rnd.sample(g, min(4, len(g)))]; b += 1
        for gid, fen in P:
            if time.time() - t0 > secs: break
            r = {"g": gid, "fen": fen, "ref": search(fen, 0, 0, plan["ref"])}
            for k, (a, c) in plan["variants"].items():
                r[k] = search(fen, a, c, plan["nodes"]); w("ntstat")
                for l in e.stdout:
                    if l.startswith("ntstat"): stat[k] = [x + y for x, y in zip(stat[k], json.loads(l[7:]))]; break
            o.write(json.dumps(r) + "\n"); o.flush()
json.dump(stat, open(out + ".stat", "w")); w("quit")
