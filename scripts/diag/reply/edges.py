"""Check the veto bound with complete reply identities on the saved pair."""
import gzip
from pathlib import Path
from statistics import mean
import sys
from chesslib import Board
from reply_pool import key

positions = {k: p for k, p, _ in (s.split('|') for s in Path(sys.argv[1]).read_text().splitlines())}
lines = Path(sys.argv[2]).read_text().splitlines()
traces = {}
with gzip.open(sys.argv[3], 'rt') as f:
    for line in f:
        tag, k, m, depth, *moves = line.split()
        assert tag == 'tried'
        traces[k, m, int(depth)] = set(moves)
depths = [0, 1, 2, 3, 5]
samples = []
for left, right in zip(lines[::2], lines[1::2], strict=True):
    fields = positions[left.split()[0]].split()
    assert fields[0] == 'fen'
    b = Board(' '.join(fields[1:7]))
    for uci in fields[8:]:
        b.make(b.from_uci(uci))
    row = []
    for line in (left, right):
        k, m, _, y, fast, check, safe, targets, noisy, land, *scores = line.split()
        undo = b.make(b.from_uci(m))
        assert not b.in_check()
        legal = b.legal()
        assert sum(1 << t for t in {r[1] for r in legal}) == int(targets)
        all_moves = {key(b, r) for r in legal}
        quiet = {r for r in all_moves if r[3] is None and r[4] is None}
        assert len(all_moves - quiet) == int(noisy)
        checks = set()
        for r in legal:
            token = key(b,r)
            if token in quiet:
                u = b.make(r)
                if b.in_check():
                    checks.add(token)
                b.unmake(u)
        assert sum(1 << t for t in {r[2] for r in checks}) == int(check)
        moved = {r for r in all_moves - quiet if r[2] == b.from_uci(m)[1]}
        tried = [{key(b, b.from_uci(r)) for r in traces[k, m, d]} for d in depths]
        assert all(t <= all_moves for t in tried)
        row.append((float(y), list(map(int, scores[::2])),
                    [all_moves, quiet, all_moves-quiet, checks, moved], tried))
        b.unmake(undo)
    samples.append(row)

print('depth family eligible better worse better5pp bound minus3 reverse extra untried_bound untried/unique ties tie_bound')
for i, depth in enumerate(depths):
    pairs = [sorted(row, key=lambda r: -r[1][i]) for row in samples]
    for j, name in enumerate(['all', 'quiet', 'noisy', 'checks', 'onto_mover']):
        gains, reverse, additional, unseen = [], [], [], []
        tied = tie_gain = 0
        unique = missed = better = worse = costly = eligible = 0
        for (x, lhs, a, tried), (y, rhs, b, _) in pairs:
            diff = a[j] - b[j]
            missing = diff - tried[i]
            unique += len(diff)
            missed += len(missing)
            benefit = 100 * max(0, y-x)
            if lhs[i] == rhs[i]:
                tied += 1
                tie_gain += benefit if diff else 0
            reverse.append(benefit if b[j]-a[j] else 0)
            additional.append(benefit if diff and not a[2]-b[2] else 0)
            gains.append(benefit if diff else 0)
            unseen.append(benefit if missing else 0)
            if diff:
                eligible += 1
                better += y > x
                worse += y < x
                costly += y-x >= .05-1e-9
        trimmed = sum(sorted(gains)[:-3])/len(pairs)
        print(depth, name, eligible, better, worse, costly, round(mean(gains),3),
              round(trimmed,3), round(mean(reverse),3), round(mean(additional),3),
              round(mean(unseen),3), f'{missed}/{unique}', tied, round(tie_gain/len(pairs),3))
