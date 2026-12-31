#!/usr/bin/env python3
"""Writes fixture.txt: positions and the rows of their pawn pairs, by a definition of its own,
which both the engine's test (src/pairs.rs) and the trainer's (tools/nnue-trainer/src/pairs.rs) read.

    python3 scripts/diag/pawn-pairs/fixture.py > scripts/diag/pawn-pairs/fixture.txt

Per line: FEN | rows of the side to move | rows of the other side, of the set `near`; | the same two of the set `files`."""
from itertools import combinations

FENS = [
    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
    # Kings on both halves, chains, a doubled and an isolated pawn, a passed one; then the other side to move.
    "2kr4/pp3p2/2p1p1p1/3pP2p/P2P1P2/2P5/2P3PP/5RK1 w - - 0 1",
    "2kr4/pp3p2/2p1p1p1/3pP2p/P2P1P2/2P5/2P3PP/5RK1 b - - 0 1",
    "1k6/8/8/1P1p4/1p1P4/8/8/6K1 b - - 0 1",
    # Pawns on their last ranks, tripled, and none at all.
    "8/P1k3pP/P7/P7/7p/7p/1K5p/8 w - - 0 1",
    "4k3/8/8/8/8/8/8/R3K3 w - - 0 1",
    "4k3/8/8/3P4/8/8/8/4K3 b - - 0 1",
    "8/8/k7/pp6/PP6/K7/8/8 w - - 0 1",
]

# Every pawn a side can see: its own first, then the enemy's, a2 to h7.
PAWNS = [(side, rank, file) for side in ("own", "enemy") for rank in range(2, 8) for file in range(1, 9)]
NEAR = [(a, b) for a, b in combinations(PAWNS, 2) if a[1:] != b[1:] and abs(a[2] - b[2]) <= 1]

def matters(a, b):
    """Whether two pawns on the same or neighbouring files can still do something for or against each other."""
    (side_a, rank_a, file_a), (side_b, rank_b, file_b) = a, b
    if side_a == side_b:
        return file_a == file_b or -2 <= rank_a - rank_b <= 2
    return rank_b > rank_a  # a is ours, and b still in front of it

SETS = [[p for p in NEAR if matters(*p)], NEAR]
ROWS = [{frozenset(pair): i for i, pair in enumerate(s)} for s in SETS]


def seen(fen, white):
    """The pawns as one side sees them: its first rank at the bottom, its king on files a to d."""
    pieces = {}
    for i, row in enumerate(fen.split()[0].split("/")):
        file = 1
        for c in row:
            if c.isdigit():
                file += int(c)
            else:
                pieces[(8 - i, file)] = c
                file += 1
    king = next(at for at, c in pieces.items() if c == ("K" if white else "k"))
    out = []
    for (rank, file), c in pieces.items():
        if c in "Pp":
            out.append(("own" if (c == "P") == white else "enemy", rank if white else 9 - rank, 9 - file if king[1] > 4 else file))
    return out


def rows(fen, white, row):
    return sorted(row[frozenset(p)] for p in combinations(seen(fen, white), 2) if frozenset(p) in row)


assert [len(s) for s in SETS] == [906, 1488]
for fen in FENS:
    white = fen.split()[1] == "w"
    print("|".join([fen, *(" ".join(map(str, rows(fen, w, r))) for r in ROWS for w in (white, not white))]))
