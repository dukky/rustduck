"""Summarize probe stdout and stderr. Units are percentage points per root."""
from collections import namedtuple
from pathlib import Path
from statistics import mean, median, stdev
import sys

Row = namedtuple("Row", "key move old y fast check safe targets noisy landing scores")
def parse(line):
    k, m, old, y, *cols = line.split()
    c = list(map(int, cols))
    return Row(k, m, int(old), float(y), *c[:6], c[6::2])

rows = list(map(parse, Path(sys.argv[1]).read_text().splitlines()))
pairs = list(zip(rows[::2], rows[1::2], strict=True))
assert all(a.key == b.key and a.old >= b.old for a, b in pairs)
print('roots', len(pairs), 'Q repeated exactly', sum(r.old == r.scores[0] for r in rows))
print('fast/exact check existence matches', sum(bool(r.fast)==bool(r.check) for r in rows),
      'both yes', sum(bool(r.fast and r.check) for r in rows),
      'miss',sum(bool(r.check and not r.fast) for r in rows),
      'false',sum(bool(r.fast and not r.check) for r in rows))
print('check destinations hit, actual, predicted',
      *(sum(f(r).bit_count() for r in rows) for f in (lambda r:r.fast&r.check,lambda r:r.check,lambda r:r.fast)))
def stats(g):
    return round(mean(g),3), round(1.96*stdev(g)/len(g)**.5,3)
def measure(ps):
    for i in range(len(rows[0].scores)):
        ordered = [(b,a) if b.scores[i]>a.scores[i] else (a,b) for a,b in ps]
        delta = [100*(b.y-a.y) for a,b in ordered]
        print('depth', [0,1,2,3,5][i], 'loss', round(mean(max(0,d) for d in delta),3),
              'gain over Q', stats([100*(w.y-(b if b.scores[0]>a.scores[0] else a).y)
                                  for (w,_),(a,b) in zip(ordered,ps)]))
        for name in ('fast','check','safe','targets','landing'):
            get = lambda r: getattr(r,name) if name!='landing' else int(bool(r.landing))
            # Unique veto in the chosen move. Assume a perfect oracle can decide
            # when to use it. One fixed decision rule also reported.
            unique = [bool(get(a) & ~get(b)) for a,b in ordered]
            gate = [bool(get(a) and not get(b)) for a,b in ordered]
            ceiling = mean(max(d,0) if u else 0 for d,u in zip(delta,unique))
            actual = [d if g else 0 for d,g in zip(delta,gate)]
            print(name, sum(unique), round(ceiling,3),sum(gate),stats(actual))
measure(pairs)
clean=[(a,b) for a,b in pairs if a.noisy==b.noisy==0]
print('no noisy replies',len(clean))
if len(clean)>1: measure(clean)
costs = {}
for line in Path(sys.argv[2]).read_text().splitlines():
    if line.startswith('nodes'): print(line)
    if not line.startswith('bench '): continue
    p, m, n, terms, t = map(int,line.split()[1:])
    if p: costs.setdefault(m,[]).append(t/n)
for m,vals in sorted(costs.items()):
    print('mode',m,'min/median/max ns per root',*(round(f(vals),1) for f in (min,median,max)))
