"""same.py MAIN REC EPD: are the trees of 200 positions the same, recorder off and on? Every info line but its times, one game's table kept."""
import os, random, re, subprocess, sys
main, rec, epd = sys.argv[1:4]
ps = random.Random(5).sample([" ".join(l.split()[:4]) + " 0 1" for l in open(epd) if l.strip()], 200)
def run(eng, mode):
    c = ["setoption name Hash value 32"] + ([f"setoption name DisMode value {mode}"] if mode is not None else [])
    for i, p in enumerate(ps):
        c += (["ucinewgame"] if i % 10 == 0 else []) + [f"position fen {p}", f"go nodes {[25000, 60000, 200000][i % 3]}", "isready"]
    # One command at a time: a search stops on a waiting command.
    q = subprocess.Popen([eng], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env={**os.environ, "RUSTDUCK_DISLOG": "/dev/null"})
    out = []
    for x in c:
        q.stdin.write(x + "\n"); q.stdin.flush()
        if x.startswith("go"):
            for l in q.stdout:
                if l.startswith(("info depth", "bestmove")): out.append(re.sub(r" (time|nps|hashfull) \d+", "", l))
                if l.startswith("bestmove"): break
    q.stdin.write("quit\n"); q.stdin.flush(); return out
a = run(main, None)
for m in (0, 1):
    b = run(rec, m); print(f"recorder {'on' if m else 'off'}: {len(a)} lines, {'all the same' if a == b else 'DIFFERENT'}")
