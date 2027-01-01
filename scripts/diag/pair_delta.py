"""Verify incremental pair IDs against full rebuilds. stdin: old FEN TAB new FEN.
Optional argument: discovery branch's little-endian u32 file of selected pair IDs.
No training or timing. Run with normal Python assertions enabled.
"""
from collections import Counter
from itertools import combinations
import bisect
import struct
import sys

KINDS = "PNBRQKpnbrqk"
AXES = [(1, 0), (0, 1), (1, 1), (1, -1)]


def ray(s, dx, dy):
    x, y = s % 8 + dx, s // 8 + dy
    while 0 <= x < 8 and 0 <= y < 8:
        yield 8*y+x
        x, y = x+dx, y+dy


RAYS = [[(list(ray(s, x, y)), list(ray(s, -x, -y))) for x, y in AXES] for s in range(64)]
BETWEEN = [[0]*64 for _ in range(64)]
for origin in range(64):
    for axis in RAYS[origin]:
        for direction in axis:
            bits = 0
            for sq in direction:
                BETWEEN[origin][sq] = bits
                bits |= 1 << sq


def parse(fen):
    cells = "".join("."*int(c) if c.isdigit() else c for c in fen.split()[0] if c != "/")
    assert len(cells) == 64
    return {i ^ 56: KINDS.index(c) for i, c in enumerate(cells) if c != "."}


def orient(board, side):
    king = next(i for i, pc in board.items() if pc == 6*side+5)
    flip = 56*side ^ (7 if king % 8 >= 4 else 0)
    return {i ^ flip: (pc+6*side) % 12 for i, pc in board.items()}, flip


def make_ids(board, pairs, allowed):
    occ = sum(1 << s for s in board)
    result = set()
    for s, t in pairs:
        a, b = sorted((64*board[s]+s, 64*board[t]+t))
        key = 3 * (a*(1535-a)//2 + b-a-1) + min(2, (BETWEEN[s][t] & occ).bit_count())
        if allowed is None or key in allowed:
            result.add(key)
    return result


START = [i*(1535-i)//2 for i in range(769)]


def endpoints(key):
    index = key//3
    a = bisect.bisect_right(START, index)-1
    return a, a+1+index-START[a]


def family(key):
    return "".join(sorted(KINDS[i//64].upper() for i in endpoints(key)))


def compile_masks(allowed):
    masks = [0]*768
    for key in allowed:
        a, b = endpoints(key)
        masks[a] |= 1 << b
        masks[b] |= 1 << a
    return masks


def local_pairs(board, stable, masks):
    if masks is not None:
        men = sum(1 << (64*k+s) for s, k in board.items())
        pairs = set()
        for s in board.keys()-stable:
            targets = masks[64*board[s]+s] & men
            while targets:
                t = ((targets & -targets).bit_length()-1) % 64
                pairs.add((min(s,t), max(s,t)))
                targets &= targets-1
        return pairs
    # Include changed endpoints once, even if both endpoints changed.
    return {(i, j) for i in board.keys()-stable for j in board if j in stable or i < j}


def exposed(stable, toggles):
    candidates = set()
    for s in toggles:
        for axis in RAYS[s]:
            left, right = [[i for i in ray_ if i in stable][:2] for ray_ in axis]
            for j, a in enumerate(left):
                for b in right[:2-j]:
                    candidates.add((a, b))
    assert len(candidates) <= 12*len(toggles)
    return candidates


def verify(rows, allowed):
    masks = None if allowed is None else compile_masks(allowed)
    stats, active, changed = Counter(), Counter(), Counter()
    for row in rows:
        old, new = map(parse, row.split("\t"))
        stats["transitions"] += 1
        stats["occupied before"] += len(old)
        stats["occupancy toggles"] += len(old.keys() ^ new.keys())
        for side in (0, 1):
            a, fa = orient(old, side)
            b, fb = orient(new, side)
            stable = {s for s in a if a[s] == b.get(s)}
            cross = exposed(stable, a.keys() ^ b.keys())
            before = make_ids(a, combinations(a, 2), allowed)
            after = make_ids(b, combinations(b, 2), allowed)
            gone = make_ids(a, local_pairs(a, stable, masks) | cross, allowed)
            added = make_ids(b, local_pairs(b, stable, masks) | cross, allowed)
            assert (before-gone) | added == after
            assert gone-added == before-after and added-gone == after-before
            active.update(before)
            changed.update(before ^ after)
            stats["perspectives"] += 1
            stats["mirror changes"] += fa != fb
            stats["active before"] += len(before)
            stats["changed rows"] += len(before ^ after)
            if fa == fb:
                stats["stable orientation"] += 1
                stats["changed rows stable orientation"] += len(before ^ after)
                stats["blocker candidates"] += len(cross)
                stats["changed stable pairs"] += len(make_ids(a, cross, allowed)-make_ids(b, cross, allowed))
    for k, v in stats.items():
        print(k, v)
    totals = Counter()
    deltas = Counter()
    for k in active.keys() | changed.keys():
        name = family(k)
        totals[name] += active[k]
        deltas[name] += changed[k]
    print("family active changed changes_per_20_active")
    for name, n in sorted(totals.items()):
        print(name, n, deltas[name], round(20*deltas[name]/n, 3) if n else "-")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions")
    chosen = None
    if len(sys.argv) == 2:
        with open(sys.argv[1], "rb") as source:
            chosen = {k for k, in struct.iter_unpack("<I", source.read())}
        if not chosen or max(chosen) >= 3*768*767//2:
            raise ValueError("provide a nonempty list of pair IDs only")
    verify(sys.stdin, chosen)
