"""Self-play that samples late move reduction decisions (build with
--features lmrprobe; see src/lmrprobe.rs). Two engine processes per game, each
keeping its own tables over the game, as in a match. Each engine's rows go to
<out>.<game>.<w|b>, with a line 'M <ply>' before every search.
Usage: lmr_signals_play.py --engine BIN --book EPD --out PREFIX --nodes 100000
       --rate 2000 --first 0 --step 1 --minutes 60
"""
import argparse, os, random, re, subprocess, time

ap = argparse.ArgumentParser()
ap.add_argument("--engine", required=True)
ap.add_argument("--book", required=True)
ap.add_argument("--out", required=True)
ap.add_argument("--nodes", type=int, default=100000)
ap.add_argument("--hash", type=int, default=64)
ap.add_argument("--rate", type=int, default=2000)
ap.add_argument("--impact", default="")  # e.g. "50 200": see lmrprobe::configure
ap.add_argument("--first", type=int, default=0)
ap.add_argument("--step", type=int, default=1)
ap.add_argument("--games", type=int, default=10**9)
ap.add_argument("--minutes", type=float, default=60)
a = ap.parse_args()
end = time.time() + a.minutes * 60
book = [" ".join(l.split()[:4]) + " 0 1" for l in open(a.book) if l.strip()]
random.Random(20261224).shuffle(book)


class Eng:
    def __init__(self, out, seed):
        self.out = out
        self.p = subprocess.Popen([a.engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                                  env=dict(os.environ, LMRPROBE_OUT=out))
        self.send(f"setoption name Hash value {a.hash}\nucinewgame\nlmrprobe {a.rate} {seed} {a.impact}")

    def send(self, s):
        self.p.stdin.write(s + "\n")
        self.p.stdin.flush()

    def go(self, pos, ply):
        with open(self.out, "a") as f:
            f.write(f"M {ply}\n")
        self.send(f"position {pos}\ngo nodes {a.nodes}")
        score = 0
        while True:
            line = self.p.stdout.readline()
            if not line:
                raise RuntimeError(f"engine died at {pos}")
            if m := re.search(r"score (\w+) (-?\d+)", line):
                score = int(m[2]) if m[1] == "cp" else 30000
            if line.startswith("bestmove"):
                return line.split()[1], score


for g in range(a.first, a.first + a.games * a.step, a.step):
    if time.time() > end:
        break
    es = [Eng(f"{a.out}.{g}.{c}", 2 * g + i + 1) for i, c in enumerate("wb")]
    fen, moves, quiet, big = book[g], [], 0, 0
    start = fen.split()[1] == "b"
    while len(moves) < 160 and quiet < 10 and big < 4 and time.time() < end:
        pos = "fen " + fen + (" moves " + " ".join(moves) if moves else "")
        mv, sc = es[(len(moves) + start) % 2].go(pos, len(moves))
        if mv == "0000":
            break
        moves.append(mv)
        quiet = quiet + 1 if abs(sc) <= 1 and len(moves) > 40 else 0
        big = big + 1 if abs(sc) > 700 else 0
    for e in es:
        e.send("quit")
        e.p.wait()
    print(g, len(moves), " ".join(moves), flush=True)
