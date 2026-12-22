"""Sample reduced quiets with the forkprobe build (src/forkprobe.rs).

Each root is a middlegame from its own UHO opening line (one root per game).
Rows go to <out>.rows (see forkprobe.rs for the letters), roots to <out>.roots.
Usage: fork_probe.py --engine BIN --out PREFIX --first 0 --count 100
"""
import argparse, json, os, random, re, subprocess, time

ap = argparse.ArgumentParser()
ap.add_argument("--engine", required=True)
ap.add_argument("--out", required=True)
ap.add_argument("--book", required=True)
ap.add_argument("--first", type=int, default=0)
ap.add_argument("--count", type=int, default=100)
ap.add_argument("--nodes", type=int, default=500000)
ap.add_argument("--rate", type=int, default=5000)
ap.add_argument("--control", type=int, default=3000)
ap.add_argument("--events", type=int, default=0)
ap.add_argument("--minutes", type=float, default=1e9)
ap.add_argument("--hash", type=int, default=32)
a = ap.parse_args()
end = time.time() + a.minutes * 60
book = [" ".join(l.split()[:4]) + " 0 1" for l in open(a.book) if l.strip()]
random.Random(20261222).shuffle(book)


class Eng:
    def __init__(self, out):
        self.p = subprocess.Popen([a.engine], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                                  env=dict(os.environ, PROBE_OUT=out))
        self.send(f"setoption name Hash value {a.hash}")

    def send(self, s):
        self.p.stdin.write(s + "\n")
        self.p.stdin.flush()

    def go(self, pos, nodes):
        self.send(f"position {pos}\ngo nodes {nodes}")
        depth, score = 0, 0
        while True:
            line = self.p.stdout.readline()
            if not line:
                raise RuntimeError(f"engine died at {pos}")
            if m := re.match(r"info depth (\d+) score (\w+) (-?\d+)", line):
                depth, score = int(m[1]), int(m[3]) if m[2] == "cp" else 30000
            if line.startswith("bestmove"):
                return line.split()[1], depth, score


for g in range(a.first, a.first + a.count):
    if time.time() > end:
        break
    rng = random.Random(g)
    rows = f"{a.out}.{g}.tmp"
    if os.path.exists(rows):
        os.remove(rows)
    e = Eng(rows)
    e.send("forkprobe 0 1 0")
    pos, moves, plies = "fen " + book[g], [], rng.randrange(8, 70)
    for _ in range(plies):
        mv, _, sc = e.go(pos + (" moves " + " ".join(moves) if moves else ""), rng.randrange(3000, 9000))
        if mv == "0000" or abs(sc) > 400:
            break
        moves.append(mv)
    moves = moves[:-1] if moves else moves
    pos += " moves " + " ".join(moves) if moves else ""
    e.send(f"ucinewgame\nforkprobe {a.rate} {g + 1} {a.control} {a.events}")
    mv, depth, sc = e.go(pos, a.nodes)
    e.send("quit")
    e.p.wait()
    n = 0
    with open(a.out + ".rows", "a") as f, open(rows) as r:
        for line in r:
            if line == "G 0 0\n":
                continue
            n += line[0] == "S"
            f.write(f"{line[0]} {g} {line[2:]}")
    os.remove(rows)
    with open(a.out + ".roots", "a") as f:
        f.write(json.dumps(dict(g=g, pos=pos, move=mv, depth=depth, score=sc, samples=n)) + "\n")
