"""Count slider patterns in opening-id TAB FEN rows on stdin. No scores used."""
from collections import Counter
import sys


def lines():
    for i in range(8):
        yield "rank", range(8*i, 8*i+8)
        yield "file", range(i, 64, 8)
    for sign in (-1, 1):
        for k in range(-7, 15):
            line = [i for i in range(64) if i%8 + sign*(i//8) == k]
            if len(line) >= 3:
                yield "diag", line


def count(rows):
    geometry = list(lines())
    assert len(geometry) == 38
    keys = {name: [Counter(), Counter()] for name in
            ("pieces", "pawns+kings", "pawns", "a-d", "e-h")}
    patterns = {name: [Counter(), Counter()] for name in ("rank", "file", "diag", "shared")}
    n = useful = 0
    for row in rows:
        opening, fen = row.strip().split("\t", 1)
        part = int(int(opening) >= 250)
        board = "".join("."*int(x) if x.isdigit() else x
                        for x in fen.split()[0].replace("/", ""))
        assert len(board) == 64
        n += 1
        pieces = tuple((i, x) for i, x in enumerate(board) if x != ".")
        pawns = tuple((i, x) for i, x in pieces if x in "pP")
        for name, key in zip(keys, (pieces, tuple(p for p in pieces if p[1] in "pPkK"),
                                    pawns, tuple(p for p in pawns if p[0]%8 < 4),
                                    tuple(p for p in pawns if p[0]%8 >= 4))):
            keys[name][part][opening, key] += 1
        for kind, line in geometry:
            sliders = "bq" if kind == "diag" else "rq"
            pattern = tuple(0 if x == "." else 1 + x.islower() + 2*(x.lower() in sliders)
                            for x in (board[i] for i in line))
            if max(pattern) < 3:
                continue
            men = [x for x in pattern if x]
            useful += any(x >= 3 and (j >= 2 or j+2 < len(men)) for j, x in enumerate(men))
            for name in (kind, "shared"):
                patterns[name][part][pattern] += 1
    print(n, "boards,", useful, "lines with two men beyond a slider in one direction")
    for name, (a, b) in keys.items():
        print(name, len(a+b), "distinct within openings", f"{1-len(a+b)/n:.2%} repeat")
    for kind, (a, b) in patterns.items():
        total = sum(b.values())
        seen = sum(v for k, v in b.items() if k in a)
        hot = set(k for k, _ in a.most_common(4096))
        print(kind, sum((a+b).values()), "lines", len(a+b), "patterns",
              seen, "of", total, "second-half occurrences seen in first", f"{seen/total:.2%}",
              "top 4096", f"{sum(b[k] for k in hot)/total:.2%}")


if __name__ == "__main__":
    count(sys.stdin)
