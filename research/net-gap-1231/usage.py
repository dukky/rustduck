#!/usr/bin/env python3
"""How often each assignment uses the outside value and how often parent and child take different scorers: usage.py CLASS ... 48 game positions from 24 openings (two moments of our own games), 10,000 nodes each, tables cleared between openings."""
import glob, os, re, subprocess, sys, chess, chess.pgn, multiprocessing as mp
def positions():
    out = []
    with open(sorted(glob.glob("games/triumviratus-9.0@10000-*.pgn"))[0]) as f:
        while len(out) < 72 and (g := chess.pgn.read_game(f)):
            if g.headers["White"] != "arm": continue
            m = [x.uci() for x in g.mainline_moves()]
            if len(m) > 70: out += [f"position fen {g.headers['FEN']} moves " + " ".join(m[:k]) for k in (8, 34, 70)]
    return out
def run(a):
    c, P = a
    e = dict(os.environ, RD_EXT_EVAL=os.getcwd() + "/eng/rd", RD_EXT_MUL="1", RD_EXT_KEY="eval", RD_EXT_END="eval", RD_EXT_MODE=c, RD_EXT_LOG="1")
    o = subprocess.run(["eng/rd"], input="".join(f"ucinewgame\n{p}\ngo nodes 10000\n" for p in P) + "extlog\nquit\n", env=e, capture_output=True, text=True).stdout
    n, u, k, d = map(int, re.search(r"extlog (\d+) (\d+) (\d+) (\d+)", o).groups()); return f"{c:16} used {100 * u / n:5.1f}%   parent and child differ {100 * d / k:5.1f}%   ({n} nodes)"
if __name__ == "__main__":
    P = positions(); print(len(P), "positions")
    with mp.Pool(int(os.environ.get("K", 2))) as p:
        for l in p.imap(run, [(c, P) for c in sys.argv[1:]]): print(l, flush=True)
