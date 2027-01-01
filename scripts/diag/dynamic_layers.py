"""Check two dynamic 16x16 layers on the archived game positions. Run from repo root."""
import gzip
import json
import sys
import tarfile
from collections import Counter

from chesslib import Board
from netref import Desc, Net, parse_fen


def add_rows(net, state, counts):
    for row, count in counts.items():
        for index, weight in enumerate(net.relation(row)):
            state[index] += count * weight


def read(matrix, query):
    for offset in (0, 256):
        output = []
        for start in range(offset, offset+256, 16):
            dot = sum(a*b for a,b in zip(matrix[start:start+16], query, strict=True))
            assert -(2**31) <= dot < 2**31
            output.append(max(-127, min(127, dot // 256)))
        query = output
    return query


def main(path):
    net = Net(Desc('net/desc/h1024.net'), 'net/nnue.bin,net/rel.bin')
    assert len(net.d.rel_columns) == 512
    moves = changed = 0
    with tarfile.open(path) as t:
        stream = gzip.GzipFile(fileobj=t.extractfile('pick.jsonl.gz'))
        for record in map(json.loads,stream):
            board = Board(record['fen'])
            if not record['mv']:
                continue
            for move in record['mv'][:-1]:
                board.make(board.from_uci(move))
            before, _ = parse_fen(board.fen())
            board.make(board.from_uci(record['mv'][-1]))
            after, _ = parse_fen(board.fen())
            for side in (0,1):
                _, rows = net.inputs(before,side)
                pieces, new_rows = net.inputs(after,side)
                old, new = Counter(rows), Counter(new_rows)
                state = [0]*512
                add_rows(net,state,old)
                original = state.copy()
                delta = new.copy()
                delta.subtract(old)
                delta = Counter({r:n for r,n in delta.items() if n})
                changed += sum(map(abs,delta.values()))
                add_rows(net,state,delta)
                rebuilt = [0]*512
                add_rows(net,rebuilt,new)
                assert state == rebuilt
                query = [max(-127,min(127,sum(col))) for col in zip(*(net.piece(p)[:16] for p in pieces))]
                assert read(state,query) == read(rebuilt,query)
                add_rows(net,state,{r:-n for r,n in delta.items()})
                assert state == original
            moves += 1
            if moves == 1000:
                break
    print(moves, 'moves, both perspectives, mean row changes per side', changed/(2*moves))


if __name__ == '__main__':
    main(sys.argv[1])
