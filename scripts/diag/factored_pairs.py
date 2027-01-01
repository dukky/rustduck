"""Check incremental pair sums on archived games using project chesslib.py."""
import gzip
import json
import random
import sys
import tarfile
from itertools import combinations

from chesslib import Board


def features(board):
    return {(piece, square) for square, piece in enumerate(board.b) if piece}


def terms(rows, active):
    a = b = diagonal = 0
    for key in active:
        x, y = rows[key]
        a += x
        b += y
        diagonal += x * y
    return a, b, diagonal


def check(rows, before, after):
    previous = terms(rows, before)
    removed = terms(rows, before - after)
    added = terms(rows, after - before)
    updated = tuple(x-y+z for x, y, z in zip(previous, removed, added))
    assert updated == terms(rows, after)
    a, b, diagonal = updated
    brute = 0
    for i, j in combinations(after, 2):
        if i[0].lower() == j[0].lower() == 'p':
            continue
        x, y = rows[i]
        u, v = rows[j]
        brute += x*v + y*u
    assert a*b - diagonal == brute


def main(path):
    rng = random.Random(101)
    rows = {(p, s): (rng.randint(-31, 31), 0 if p.lower() == 'p' else rng.randint(-31, 31))
            for p in 'PNBRQKpnbrqk' for s in range(64)}
    count = changes = 0
    with tarfile.open(path) as archive:
        with gzip.GzipFile(fileobj=archive.extractfile('pick.jsonl.gz')) as stream:
            for record in map(json.loads, stream):
                board = Board(record['fen'])
                for move in record['mv']:
                    before = features(board)
                    undo = board.make(board.from_uci(move))
                    after = features(board)
                    check(rows, before, after)
                    board.unmake(undo)
                    assert features(board) == before
                    check(rows, after, before)
                    board.make(board.from_uci(move))
                    changes += len(before ^ after)
                    count += 1
                    if count == 6000:
                        print(count, 'moves checked both ways, mean changed features', changes/count)
                        return
    raise ValueError('Expected at least 6000 moves')


if __name__ == '__main__':
    main(sys.argv[1])
