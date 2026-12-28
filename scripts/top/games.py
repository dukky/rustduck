#!/usr/bin/env python3
"""Match PGNs -> one JSON line a game: start position, moves in UCI, each mover's score (its own view, centipawns, mates
as +-3000), depth and time, result from our side. games.py OUT.jsonl.gz TAG=DIR ..."""
import glob, gzip, json, re, sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from chesslib import Board
TOK = re.compile(r"\{([^}]*)\}|(\S+)")
EV = re.compile(r"([+-]?)(M?)(\d+(?:\.\d+)?)/(\d+) ([\d.]+)s")
bad = 0
with gzip.open(sys.argv[1], "wt") as out:
    for spec in sys.argv[2:]:
        tag, d = spec.split("=")
        n = 0
        for path in sorted(glob.glob(d + "/**/games-*.pgn", recursive=True)):
            for g in open(path, errors="replace").read().split("[Event ")[1:]:
                h, body = g.split("\n\n", 1)
                t = dict(re.findall(r'\[(\w+) "([^"]*)"\]', h))
                if t["Result"] not in ("1-0", "0-1", "1/2-1/2"):
                    bad += 1; continue
                us = t["White"].startswith("rustduck")
                res = {"1-0": 1.0, "0-1": 0.0, "1/2-1/2": 0.5}[t["Result"]]
                b = Board(t.setdefault("FEN", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1")); mv = []
                try:
                    for m in TOK.finditer(body):
                        if m[1] is not None:
                            e = EV.match(m[1])
                            if e and mv:
                                v = 3000 if e[2] else min(3000, round(float(e[3]) * 100))
                                mv[-1][1:] = [-v if e[1] == "-" else v, int(e[4]), float(e[5])]
                            continue
                        w = m[2]
                        if re.fullmatch(r"\d+\.+|1-0|0-1|1/2-1/2|\*", w):
                            continue
                        x = b.san(w); mv.append([b.uci(x), None, 0, 0.0]); b.make(x)
                except (ValueError, IndexError) as e:
                    bad += 1; print("skip:", e, file=sys.stderr); continue
                out.write(json.dumps(dict(tag=tag, id=f"{os.path.basename(path)}:{n}", rnd=os.path.basename(path) + ":" + t["Round"].split(".")[0], fen=t["FEN"], white=us, res=res if us else 1 - res,
                                          term=t.get("Termination"), mv=mv)) + "\n")
                n += 1
        print(tag, n, "games")
print("bad", bad)
