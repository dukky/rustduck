"""Offline counterfactual after a failed first move. See the accompanying note."""
from math import log
from pathlib import Path
from random import Random
import sys
import tarfile

from quiet_survivors import records


def report(rows):
    # Bottom quarter by each signal, with fractional credit for ties.
    n = len(rows)
    positives = sum(y > 0 for _, y in rows)
    clear = sum(y >= 60 for _, y in rows)
    print('failed, positive, clear:', n, positives, clear)
    losses = []
    for j, name in enumerate(['unrestricted', 'excluded', 'first result', 'picker gap', 'runner up']):
        xs = [x[j] for x, _ in rows]
        cut = sorted(xs)[n//4]
        tie = (n/4 - sum(x < cut for x in xs))/xs.count(cut)
        weights = [tie if x == cut else int(x < cut) for x in xs]
        miss = [w*int(y > 0) for w, (_, y) in zip(weights, rows)]
        losses.append(miss)
        print(name, 'miss, clear miss:', round(sum(miss), 1),
              round(sum(w for w, (_, y) in zip(weights, rows) if y >= 60), 1))
    # Conditional on the empirical thresholds, one paired observation per root.
    diff = [a-b for a,b in zip(*losses[:2])]
    rng = Random(37)
    boot = sorted(sum(rng.choices(diff, k=n)) for _ in range(1000))
    print('fewer misses, fixed thresholds:', *(round(x,1) for x in (sum(diff),boot[25],boot[974])))


def replay(folder):
    roots = list(records(folder/'pos.txt'))
    outside = {k:y for k,_,y in records(folder/'judge.txt')}
    nets = {}
    with tarfile.open(folder/'net-values-and-census.tgz') as t:
        for net in ('EMBED', '1223-kb64a-full'):
            vals = {k.decode(): list(map(int, v)) for tag,k,*v in
                    (line.split() for line in t.extractfile(f'bout/{net}.txt')) if tag == b'Q'}
            nets[net] = {k:dict(zip(y,vals[k],strict=True)) for k,_,y in roots}
    for picker, predictor in (tuple(nets), tuple(reversed(nets))):
        for shift in (0,-50,50,'fixed',None):
            rows = []
            for k,_,y in roots:
                if len(y)<5:
                    continue
                p, q = nets[picker][k], nets[predictor][k]
                m = min(y,key=lambda move:(-p[move],move))
                rest = y.keys()-{m}
                # Undo the Rustduck generator's logistic transform.
                score = lambda move: 300*log(y[move]/(1-y[move]))
                if shift is None:
                    if k not in outside:
                        continue
                    alpha = 0
                    # Only the sign is comparable across judges.
                    target = max(outside[k][r] for r in rest)-.5
                else:
                    alpha = p[m]+shift if shift != 'fixed' else 0
                    if shift == 'fixed' and abs(p[m])>100:
                        continue
                    target = max(map(score,rest))-alpha
                if abs(alpha)>450 or score(m)>alpha:
                    continue
                rows.append(((max(q.values())-alpha, max(q[r] for r in rest)-alpha,
                              score(m)-alpha, max(p[r] for r in rest)-alpha,
                              sorted(q.values())[-2]-alpha),target))
            print(picker, 'offset', shift if shift is not None else 'outside, fixed zero (ignore clear)')
            report(rows)


if __name__ == '__main__':
    replay(Path(sys.argv[1]))
