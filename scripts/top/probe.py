#!/usr/bin/env python3
"""Black-box probe: which commands an engine answers, and what (static evaluation, nodes 1, depth 1)."""
import subprocess, sys, time, threading, queue
FENS = {
    "start": "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    "white knight down, white moves": "r1bqkbnr/pppppppp/2n5/8/8/2N5/PPPPPPPP/R1BQKB1R w KQkq - 0 1",
    "white knight down, black moves": "r1bqkbnr/pppppppp/2n5/8/8/2N5/PPPPPPPP/R1BQKB1R b KQkq - 0 1",
    "same, 60 half-moves without progress": "r1bqkbnr/pppppppp/2n5/8/8/2N5/PPPPPPPP/R1BQKB1R b KQkq - 60 90",
    "middlegame": "r1bq1rk1/pp2b1pp/n1pp1n2/3P1p2/2P1p3/2N1P2N/PP2BPPP/R1BQ1RK1 b - - 2 10",
    "endgame": "8/5k2/1pnrp1p1/p1p4p/P6P/4R1PK/1P3P2/4R3 b - - 1 38",
}


class E:
    def __init__(self, path):
        self.p = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, bufsize=1, errors="replace")
        self.q = queue.Queue()
        threading.Thread(target=lambda: [self.q.put(l.rstrip()) for l in self.p.stdout] + [self.q.put(None)], daemon=True).start()

    def send(self, s):
        self.p.stdin.write(s + "\n"); self.p.stdin.flush()

    def until(self, tok, t=10):
        out, end = [], time.time() + t
        while time.time() < end:
            try:
                l = self.q.get(timeout=max(0.01, end - time.time()))
            except queue.Empty:
                break
            if l is None:
                out.append("<<died>>"); break
            out.append(l)
            if l.startswith(tok):
                break
        return out


for path in sys.argv[1:]:
    print(f"\n######## {path}")
    e = E(path); e.send("uci"); print("\n".join(l for l in e.until("uciok") if "Syzygy" not in l))
    for name, fen in FENS.items():
        print(f"--- {name}: {fen}")
        e.send("ucinewgame"); e.send("position fen " + fen)
        e.send("eval"); e.send("isready"); r = e.until("readyok")
        print("  eval:", "\n        ".join(r[-14:]))
        for go in ("go nodes 1", "go depth 1", "go nodes 25000"):
            e.send(go); r = e.until("bestmove"); print(f"  {go}:", "\n        ".join(r[-2:]))
    n = 3000
    t = time.time()
    for _ in range(n // 3):
        for k in ("middlegame", "endgame", "start"):
            e.p.stdin.write("position fen " + FENS[k] + "\neval\n")
    e.send("isready"); e.until("readyok", 120); print(f"  {n} eval in {time.time() - t:.2f} s")
    t = time.time()
    for _ in range(300):
        e.send("position fen " + FENS["middlegame"]); e.send("go depth 1"); e.until("bestmove")
    print(f"  300 depth 1 in {time.time() - t:.2f} s")
    e.send("quit")
