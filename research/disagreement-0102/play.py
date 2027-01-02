"""Self-play of one binary with the recorder on. play.py ENGINE EPD OUTDIR FIRST LAST NODES STEP: games FIRST, FIRST+STEP, ... below LAST"""
import os, random, subprocess, sys
eng, epd, out = sys.argv[1:4]; first, last, nodes, step = map(int, sys.argv[4:8])
ops = random.Random(102).sample([" ".join(l.split()[:4]) + " 0 1" for l in open(epd) if l.strip()], 4000)
class E:
    def __init__(s, log, seed):
        s.p = subprocess.Popen([eng], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env={**os.environ, "RUSTDUCK_DISLOG": log, "RUSTDUCK_DISSEED": str(seed)})
        s.w("setoption name Hash value 32"); s.w("setoption name DisMode value 1")
    def w(s, x): s.p.stdin.write(x + "\n"); s.p.stdin.flush()
    def go(s, pos):
        s.w(pos); s.w(f"go nodes {nodes}"); sc = 0
        for l in s.p.stdout:
            t = l.split()
            if "score" in t:
                i = t.index("score"); sc = int(t[i + 2]) if t[i + 1] == "cp" else 30000 * (1 if int(t[i + 2]) > 0 else -1)
            if t and t[0] == "bestmove": return t[1], sc
        raise SystemExit("engine died")
for g in range(first, last, step):
    log = f"{out}/g{g}.log"
    if os.path.exists(log): continue
    part = log + ".part"
    if os.path.exists(part): os.remove(part)
    a = [E(part + str(i), 2 * g + i + 1) for i in (0, 1)]
    ms, quiet = [], 0
    for ply in range(200):
        mv, sc = a[ply % 2].go(f"position fen {ops[g]}" + (" moves " + " ".join(ms) if ms else ""))
        if mv in ("(none)", "0000") or abs(sc) > 1500: break
        quiet = quiet + 1 if abs(sc) < 8 else 0
        if quiet > 12 and ply > 80: break
        ms.append(mv)
    for e in a: e.w("quit"); e.p.wait()
    with open(part, "w") as f:
        for i in (0, 1): f.write(open(part + str(i)).read())
    for i in (0, 1): os.remove(part + str(i))
    os.rename(part, log); print(g, len(ms), flush=True)
