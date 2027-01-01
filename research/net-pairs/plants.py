"""plants.py COUNTS > plants.txt: twelve groups (kinds, step, class) drawn at random among those with 5,000 cases or more in `ap-count data/donor.bin 1200000`, 0.10 of a logit each, signs drawn too. Seed fixed before the counts were read."""
import random, sys
g = [int(l.split('\t')[0]) for l in open(sys.argv[1]) if int(l.split('\t')[1]) >= 5000]; r = random.Random(20270101)
print(','.join(f"{x}:{r.choice((-0.1, 0.1))}" for x in r.sample(g, 12)))
K = 'PNBRQK'
for x in random.Random(20270101).sample(g, 12):
    c, s, ab = x % 3, x // 3 % 225, x // 675; n = lambda k: ('own ' if k < 6 else 'enemy ') + K[k % 6]
    print(f"{n(ab // 12)} - {n(ab % 12)}, files {s % 15 - 7}, ranks {s // 15 - 7}, between {c}", file=sys.stderr)
