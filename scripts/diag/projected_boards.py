"""Within-root reuse on the thin archived sample. No search or training."""
import gzip
import sys
import tarfile
from collections import defaultdict
from itertools import groupby


def board(fen):
    squares = []
    for char in fen.split()[0]:
        if char.isdigit():
            squares.extend('.' * int(char))
        elif char != '/':
            squares.append(char)
    assert len(squares) == 64
    return tuple((s, p) for s,p in enumerate(squares) if p != '.')


def views(pieces):
    yield 'full', pieces
    yield 'pawns', tuple(x for x in pieces if x[1].lower() == 'p')
    for side in (True, False):
        yield 'army', tuple((s,p) for s,p in pieces if p.isupper() == side)
        yield 'pawn wing', tuple((s,p) for s,p in pieces if (s%8<4)==side and p.lower()=='p')
    for width,height in ((2,2),(2,4),(4,4),(4,8),(8,1)):
        groups = [[] for _ in range(64//(width*height))]
        for square,piece in pieces:
            index = (square//8//height)*(8//width) + square%8//width
            groups[index].append((square,piece))
        for index,group in enumerate(groups):
            yield f'{width}x{height}', (index, tuple(group))


def run(stream):
    total, reused, distinct = defaultdict(int), defaultdict(int), defaultdict(int)
    roots = positions = 0
    for _, group in groupby(stream, key=lambda line: line.rsplit(b'|',1)[1].strip()):
        if roots == 1000:
            break
        sets = defaultdict(set)
        for line in group:
            positions += 1
            for name, key in views(board(line.decode())):
                # Keep each half separate even for an empty projection.
                key = (total[name] % 2 if name in ("army","pawn wing") else 0, key)
                total[name] += 1
                reused[name] += key in sets[name]
                sets[name].add(key)
        roots += 1
        for name, keys in sets.items():
            distinct[name] += len(keys)
    print(roots, positions)
    for name in total:
        print(name, round(100*reused[name]/total[name],2), round(distinct[name]/roots,2))


if __name__ == '__main__':
    with tarfile.open(sys.argv[1]) as archive:
        run(gzip.GzipFile(fileobj=archive.extractfile('es.gz')))
