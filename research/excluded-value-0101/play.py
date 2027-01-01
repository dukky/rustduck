"""Self-play of one binary with the parent log on. play.py ENGINE EPD OUT GAMES NODES EVERY SEED SAMPLE"""
import os, random, subprocess, sys
eng, epd, out, games, nodes, every, seed, sample = sys.argv[1:4] + [int(x) for x in sys.argv[4:9]]
ops = random.Random(77).sample([l.split(" bm")[0].split(";")[0].strip() for l in open(epd) if l.strip()], 4000)
class E:
    def __init__(s, log):
        s.p = subprocess.Popen([eng], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1, env={**os.environ, "RUSTDUCK_EXLOG": log})
        s.w("setoption name Hash value 32"); s.w(f"setoption name ExSample value {sample}"); s.w("setoption name ExMinDepth value " + os.environ.get("MIN", "3"))
    def w(s, x): s.p.stdin.write(x + "\n"); s.p.stdin.flush()
    def go(s, pos, log):
        s.w(f"setoption name ExMode value {int(log)}"); s.w(pos); s.w(f"go nodes {nodes}")
        sc = 0
        for l in s.p.stdout:
            t = l.split()
            if "score" in t:
                i = t.index("score"); sc = int(t[i + 2]) if t[i + 1] == "cp" else 30000 * (1 if int(t[i + 2]) > 0 else -1)
            if t and t[0] == "bestmove": return t[1], sc
for g in range(seed, seed + games):
    log = f"{out}/g{g}.log"
    if os.path.exists(log): continue
    a = [E(log + ".0"), E(log + ".1")]
    fen = ops[g]; fen = fen if len(fen.split()) >= 6 else " ".join(fen.split()[:4]) + " 0 1"
    ms, quiet = [], 0
    for ply in range(160):
        mv, sc = a[ply % 2].go(f"position fen {fen}" + (" moves " + " ".join(ms) if ms else ""), ply % every in (0, 1) if every > 1 else True)
        if mv in ("(none)", "0000") or abs(sc) > 1500: break
        quiet = quiet + 1 if abs(sc) < 8 else 0
        if quiet > 12 and ply > 80: break
        ms.append(mv)
    for e in a: e.w("quit"); e.p.wait()
    open(log, "w").write("".join(open(log + s).read() for s in (".0", "") if s) + "")
    with open(log, "a") as f: f.write("X\n" + open(log + ".1").read())
    os.remove(log + ".0"); os.remove(log + ".1")
    print(g, len(ms), flush=True)
