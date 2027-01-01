"""Offline replay. Pass the tactical-rank-1229 archive directory. Put the project board
reader from 46d8ce8e:research/bet-second-opinion-1231/chesslib.py on PYTHONPATH."""
from pathlib import Path
from collections import Counter
import sys
import tarfile


def quiet_moves(pos, moves):
    from chesslib import Board
    fields = pos.split()
    fen = " ".join(fields[1:7]) if fields[0] == 'fen' else 'rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1'
    b = Board(fen)
    if 'moves' in fields:
        for m in fields[fields.index('moves')+1:]:
            b.make(b.from_uci(m))
    result = []
    if b.in_check():
        return result
    for m in moves:
        a, z, promo = move = b.from_uci(m)
        if promo or b.b[z] or (b.b[a] in 'Pp' and a%8 != z%8):
            continue
        undo = b.make(move)
        if not b.in_check():
            result.append(m)
        b.unmake(undo)
    return result


def records(path):
    with path.open() as f:
        for line in f:
            key, pos, labels = line.strip().split('|')
            yield key, pos, {t.split(':')[0]: float(t.split(':')[1]) for t in labels.split()}


def report(data, scores):
    c = Counter()
    # Average over random tie breaks for the two-move shortlist.
    for key, pos, y in data:
        moves = quiet_moves(pos, y)
        if len(moves) < 4:
            continue
        q = scores[key]
        top = max(y.values())
        best = max(y[m] for m in moves)
        ordering = sorted(moves, key=q.get, reverse=True)
        first, second = ordering[:2]
        lead = q[first]-q[second]
        bin_id = 0 if lead < 20 else 1 if lead < 60 else 2
        c[bin_id, 'n'] += 1
        c[bin_id, 'clear'] += y[first] - max(v for m,v in y.items() if m != first) >= .05-1e-9
        c[bin_id, 'bad'] += top-y[first] >= .05-1e-9
        if best < top - 1e-6:
            continue
        c['quiet best'] += 1
        cutoff = q[ordering[1]]
        sure = [m for m in moves if q[m] > cutoff]
        tied = [m for m in moves if q[m] == cutoff]
        for hard in [False, True]:
            # A unique quiet move beats every alternative by at least five points.
            if hard and sum(v > top-.05+1e-9 for v in y.values()) != 1:
                continue
            s = 'only' if hard else 'any'
            c[s+' roots'] += 1
            c[s+' choices'] += len(moves)
            good = [m for m in moves if y[m] >= top-1e-6]
            c[s+' random'] += 1-(len(moves)-len(good))*(len(moves)-len(good)-1)/(len(moves)*(len(moves)-1))
            miss = 0 if any(m in good for m in sure) else 1
            bad = sum(m not in good for m in tied)
            for j in range(2-len(sure)):
                miss *= (bad-j)/(len(tied)-j)
            c[s+' top2'] += 1-miss
            c[s+' top1'] += sum(m in good for m in moves if q[m] == q[ordering[0]])/sum(q[m] == q[ordering[0]] for m in moves)
    for i, label in enumerate(['<20', '20..59', '60+']):
        print(label, 'roots, unique winners, costly first choices',
              c[i, 'n'], c[i, 'clear'], c[i, 'bad'])
    for s in ['any','only']:
        n = c[s+' roots']
        print(s, n, 'mean quiet count, random two, Q first, Q first two',
              *(round(c[s+' '+k]/n, 4) for k in ['choices','random','top1','top2']))


if __name__ == '__main__':
    folder = Path(sys.argv[1])
    roots = list(records(folder/'pos.txt'))
    for net in ['EMBED', '1223-kb64a-full']:
        print(net)
        with tarfile.open(folder/'net-values-and-census.tgz') as t:
            values = {k.decode(): list(map(int, vals)) for label,k,*vals in
                      (l.split() for l in t.extractfile(f'bout/{net}.txt')) if label == b'Q'}
        scores = {k: dict(zip(y, values[k], strict=True)) for k, _, y in roots}
        for name, data in [('own', roots), ('external', list(records(folder/'judge.txt')))]:
            print(name, len(data))
            report(data, scores)
