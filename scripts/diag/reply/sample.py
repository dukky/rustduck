"""Read archived Q ranks in their original move order. Emit the judge roots."""
from pathlib import Path
import sys
import tarfile

folder = Path(sys.argv[1])
with tarfile.open(folder / 'net-values-and-census.tgz') as t:
    q = {k.decode(): scores for tag, k, *scores in
         (line.split() for line in t.extractfile('bout/EMBED.txt')) if tag == b'Q'}
ranks = {}
for line in (folder / 'pos.txt').read_text().splitlines():
    key, pos, row = line.split('|')
    y = [m.split(':')[0] for m in row.split()]
    ranks[key] = pos, dict(zip(y, map(int, q[key]), strict=True))
for line in (folder / 'judge.txt').read_text().splitlines():
    key, pos, row = line.split('|')
    original, scores = ranks[key]
    assert original == pos
    judge = dict(m.split(':') for m in row.split())
    assert scores.keys() == judge.keys()
    print(key, pos, ' '.join(f'{m}:{scores[m]}:{judge[m]}' for m in scores), sep='|')
