"""Incremental 2x2 to whole-board table tree with synthetic, deterministic weights."""
import gzip
import json
import sys
import tarfile
from random import Random

from chesslib import Board

LANES = 16
PIECES = '.PNBRQKpnbrqk'
rng = Random(1)
leaf = rng.randbytes(13**4 * LANES)
tables = [rng.randbytes(256 * LANES) for _ in range(15)]


def path(square):
    x, y = square%8, square//8
    # Siblings first differ by y bit 1, then x bit 1, y bit 2, x bit 2.
    tile = 16 + (x//4)*8 + (y//4)*4 + (x//2%2)*2 + y//2%2
    return tile, 13**(x%2 + 2*(y%2))


def build(board):
    keys = [0]*32
    for square,piece in enumerate(board):
        tile,weight = path(square)
        keys[tile] += PIECES.index(piece or '.')*weight
    state = [None]*32
    update(keys,state,set(range(16,32)))
    return keys,state


def update(keys,state,changed):
    count = 0
    while changed:
        parents = set()
        for node in changed:
            count += 1
            if node>=16:
                start = keys[node]*LANES
                value = bytes(v&15 for v in leaf[start:start+LANES])
            else:
                a,b = state[2*node:2*node+2]
                table = tables[node-1]
                value = bytes(table[256*i+16*a[i]+b[(i+node)%LANES]]&15 for i in range(LANES))
            if value!=state[node]:
                state[node] = value
                if node>1:
                    parents.add(node//2)
        changed = parents
    return count


def apply(keys,state,before,after):
    changed = set()
    for square,(old,new) in enumerate(zip(before,after)):
        if old!=new:
            tile,weight = path(square)
            keys[tile] += weight*(PIECES.index(new or '.')-PIECES.index(old or '.'))
            changed.add(tile)
    work = update(keys,state,changed)
    assert (keys,state)==build(after)
    return work


def replay(pathname):
    work = []
    with tarfile.open(pathname) as archive:
        stream = gzip.GzipFile(fileobj=archive.extractfile('pick.jsonl.gz'))
        for record in map(json.loads,stream):
            if not record['mv']:
                continue
            board = Board(record['fen'])
            for move in record['mv'][:-1]:
                board.make(board.from_uci(move))
            before = board.b.copy()
            keys,state = build(before)
            undo = board.make(board.from_uci(record['mv'][-1]))
            after = board.b.copy()
            work.append(apply(keys,state,before,after))
            board.unmake(undo)
            assert board.b == before
            apply(keys,state,after,before)
    print(len(work),sum(work)/len(work),max(work))


if __name__=='__main__':
    replay(sys.argv[1])
