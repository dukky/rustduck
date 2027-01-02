#!/usr/bin/env python3
"""How large one net's scores are against another's, on held-out positions.

    python3 scripts/net_scale.py TRAINER NEW REFERENCE OUT POSITIONS... [-- switches of the trainer for NEW only]

NEW and REFERENCE: the trainer's files (rows beside them as .rel); POSITIONS: files of 32-byte records, 40,000 taken
from each, evenly. Both nets are evaluated by `nnue-trainer fen-eval`. Counted are positions whose mean of the two scores
is under 400 centipawns: a choice by one net's score alone would favour the other.

The factor is the ratio of the two root mean squares. A straight-line fit of one on the other reads low by as much as the
nets disagree (both fits are printed: the truth lies between them). OUT gets the mean factor over the files."""
import math, os, subprocess, sys

SWITCHES = "--buckets 8 --king-buckets kb64-a --head pairwise-skip --rel full --rel-width 512".split()
TAKE, MOST = 40_000, 400


def fen(r):
    """A record: occupied squares, a half byte for each of them (kind, 8 more for black), score, result, side to move."""
    occ, board, n = int.from_bytes(r[:8], "little"), [""] * 64, 0
    for s in range(64):
        if occ >> s & 1:
            x = r[8 + n // 2] >> 4 * (n & 1) & 15
            board[s], n = ("pnbrqk" if x & 8 else "PNBRQK")[x & 7], n + 1
    rows = []
    for rank in range(7, -1, -1):
        row, empty = "", 0
        for x in board[8 * rank : 8 * rank + 8]:
            if x:
                row, empty = row + (str(empty) if empty else "") + x, 0
            else:
                empty += 1
        rows.append(row + (str(empty) if empty else ""))
    return f"{'/'.join(rows)} {'b' if r[27] == 1 else 'w'} - - 0 1"


def scores(trainer, net, fens, more):
    out = subprocess.run([trainer, "fen-eval", "--net", net, "--fens", fens, *SWITCHES, *more], check=True, capture_output=True, text=True).stdout
    return [float(x.rsplit("|", 1)[1]) for x in out.splitlines() if "|" in x]


def main():
    args = sys.argv[1:]
    args, more = (args[: args.index("--")], args[args.index("--") + 1 :]) if "--" in args else (args, [])
    trainer, new, ref, out, *files = args
    factors = []
    for path in files:
        data = open(path, "rb").read()
        n = len(data) // 32
        assert n * 32 == len(data) and n >= TAKE, f"{path}: not {TAKE} records of 32 bytes"
        fens = [fen(data[32 * i : 32 * i + 32]) for i in range(0, n, n // TAKE)][:TAKE]
        with open(out + ".fens", "w") as f:
            f.write("\n".join(fens) + "\n")
        a, b = scores(trainer, new, out + ".fens", more), scores(trainer, ref, out + ".fens", [])
        assert len(a) == len(b) == TAKE, (len(a), len(b))
        kept = [(x, y) for x, y in zip(a, b) if abs(x + y) < 2 * MOST]
        xx, yy, xy = (sum(p[i] * p[j] for p in kept) for i, j in ((0, 0), (1, 1), (0, 1)))
        factors.append(math.sqrt(xx / yy))
        print(f"{os.path.basename(path)}: {len(kept)} of {TAKE} positions, new net's scores {factors[-1]:.4f} of the reference's (fits {xy / yy:.4f} and {xx / xy:.4f}), r {xy / math.sqrt(xx * yy):.4f}")
    os.unlink(out + ".fens")
    mean = sum(factors) / len(factors)
    print(f"factor {mean:.4f}")
    open(out, "w").write(f"{mean:.5f}\n")


if __name__ == "__main__":
    main()
