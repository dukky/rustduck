#!/usr/bin/env python3
"""Writes fixture.txt: positions and the rows of their triples through one blocker, by a definition of its own, which
both the engine's test (src/rel/xray.rs) and the trainer's (tools/nnue-trainer/src/rel.rs) read.

    python3 scripts/diag/xray/fixture.py > scripts/diag/xray/fixture.txt

Per line: FEN | rows of the side to move | rows of the other side."""
from games import parse, relations

KINDS = "pnbrqk"
FENS = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    # Pins of both colours on both wings, a king on files e-h and one on a-d.
    "r2qk2r/ppp2ppp/2np1n2/1B2p1B1/1b2P1b1/2NP1N2/PPP2PPP/R2QK2R w KQkq - 0 1",
    "r2qk2r/ppp2ppp/2np1n2/1B2p1B1/1b2P1b1/2NP1N2/PPP2PPP/R2QK2R b KQkq - 0 1",
    "2kr3r/ppp2ppp/8/8/8/8/PPP2PPP/2RR2K1 b - - 0 1",
    # Batteries, a skewer, an x-ray through a king.
    "3r2k1/3r1ppp/3q4/8/8/3Q4/3R1PPP/3R2K1 w - - 0 1",
    "4q3/8/4k3/8/8/4K3/8/4R2B w - - 0 1",
    "1k6/8/8/8/8/8/1Q6/BK5q w - - 0 1",
    "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ w - - 0 1",
    "k1rrrrrr/1rrr4/8/8/8/8/4RRR1/RRRRRR1K b - - 0 1",
    "r1b2rk1/pp1n1pbp/1qpp1np1/4p3/2PPP3/2N2NPP/PPQ2PBK/R1BR4 b - - 0 1",
]

def rows(b, stm, p):
    king = next(s for s, x in b.items() if x == ("K" if p == 0 else "k"))
    fx, fr = (7 if king[0] >= 4 else 0), (7 if p == 1 else 0)
    def code(x):
        return (x.isupper() != (p == 0)) * 6 + KINDS.index(x.lower())
    out = []
    for a, _, blocker, at, target, _ in relations(b)[1]:
        ac = code(a)
        slider = (ac // 6) * 3 + ac % 6 - 2
        square = 8 * (at[1] ^ fr) + (at[0] ^ fx)
        out.append(((slider * 12 + code(blocker)) * 12 + code(target)) * 64 + square)
    return sorted(out)

for fen in FENS:
    stm = 0 if fen.split()[1] == "w" else 1
    b = parse(fen)
    print("|".join([fen, *(" ".join(map(str, rows(b, stm, p))) for p in (stm, 1 - stm))]))
