"""How many fresh replies can veto a leader surviving a null window?"""
from collections import Counter
import gzip
from pathlib import Path
import sys
from chesslib import Board
from reply_pool import key

positions = {k: p for k, p, _ in (s.split('|') for s in Path(sys.argv[1]).read_text().splitlines())}
lines = Path(sys.argv[2]).read_text().splitlines()
narrow = Path(sys.argv[3]).read_text().splitlines()
traces = {}
with gzip.open(sys.argv[4], 'rt') as f:
    for line in f:
        tag, k, m, depth, *moves = line.split()
        assert tag == 'tried'
        traces[k, m, int(depth)] = set(moves)

depths = [0, 1, 2, 3, 5]
counts = {d: Counter() for d in depths}
def check_tokens(board):
    result = set()
    for r in board.legal():
        token = key(board, r)
        if token[3] or token[4]:
            continue
        u = board.make(r)
        if board.in_check():
            result.add(token)
        board.unmake(u)
    return result

for left, right, test in zip(lines[::2], lines[1::2], narrow, strict=True):
    k, m, q, y = left.split()[:4]
    assert test.split()[:4] == [k, m, q, y]
    fields = positions[k].split()
    b = Board(' '.join(fields[1:7]))
    for uci in fields[8:]:
        b.make(b.from_uci(uci))
    _, other, threshold, z = right.split()[:4]
    undo = b.make(b.from_uci(other))
    rivals = {key(b,r) for r in b.legal()}
    rival_checks = check_tokens(b)
    b.unmake(undo)
    b.make(b.from_uci(m))
    unique = {key(b,r) for r in b.legal()} - rivals
    checks = check_tokens(b) - rival_checks
    for i, d in enumerate(depths):
        c = counts[d]
        c['n'] += 1
        c['nodes'] += int(test.split()[11+2*i])
        if int(test.split()[10+2*i]) <= int(threshold):
            # The leader already failed to beat the threshold.
            continue
        c['pass'] += 1
        seen = {key(b, b.from_uci(r)) for r in traces[k, m, d]}
        missed = unique - seen
        c['unique'] += len(unique)
        c['unseen'] += len(missed)
        benefit = 100 * max(0, float(z) - float(y))
        c['loss'] += benefit
        if checks - seen:
            c['effect'] += benefit
        if missed:
            c['eligible'] += 1
            c['gain'] += benefit
            if missed & checks:
                c['check'] += benefit
            if int(left.split()[10+2*i]) <= int(threshold):
                c['flip'] += 1
                c['flipped'] += benefit
            c['costly'] += benefit >= 5-1e-8
            if any(r[3] is None and r[4] is None for r in missed):
                c['quiet'] += benefit
print('depth passed unique unseen eligible costly loss bound quiet_bound check_bound changed_check_bound mean_nodes flips flip_bound')
for d,c in counts.items():
    print(d, *(c[k] for k in ('pass','unique','unseen','eligible','costly')),
          *(round(c[k]/c['n'],3) for k in ('loss','gain','quiet','check','effect','nodes')), c['flip'], round(c['flipped']/c['n'],3))
