"""Split each game's turns into ply chunks so the collector samples one turn per chunk; drop turns already traced."""
import json, sys, random
src, traced, out, nparts, chunk = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
used = set()
for path in traced.split(','):
    for l in open(path):
        t = json.loads(l); used.add((t['game'].split('#')[0], t['ply']))
rows = {}
for line in open(src):
    f = line.rstrip('\n').split('\t')
    game, ply = f[0], int(f[5])
    if (game, ply) in used: continue
    rows.setdefault(f"{game}#{ply // chunk}", []).append(line)
keys = sorted(rows); random.Random(5).shuffle(keys)
outs = [open(f"{out}.{i}", 'w') for i in range(nparts)]
for i, k in enumerate(keys):
    for line in rows[k]:
        g, rest = line.split('\t', 1)
        outs[i % nparts].write(f"{k}\t{rest}")
print(len(keys), 'chunks')
