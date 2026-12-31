"""second.py PART PARTS: step 2 for differing moves losing 2 hundredths or more, and a tenth of the others: s2.PART."""
import sys, json, os, math, random
from eng import E
a, n = int(sys.argv[1]), int(sys.argv[2]); out = f's2.{a}'; done = {json.loads(l)['id'] for l in open(out)} if os.path.exists(out) else set()
sg = lambda x: 1 / (1 + math.exp(-max(-40, min(40, x)))); es = lambda v: (sg(v[0] / 82) + sg(v[1] / 88)) / 2
F = {int(l.split('\t')[0]): l.rstrip('\n').split('\t')[9] for l in open('pos.tsv')}; J = []
for q in range(4):
    for l in open(f's1.{q}'):
        r = json.loads(l); m = r['m'][1]
        if not r['k'] or m not in r['k']: continue
        k = {x: es(v) for x, v in r['k'].items()}; b = max(k, key=k.get); d = k[b] - k[m]
        if b == m: continue
        big = d >= .02
        if big or random.Random(r['id']).random() < .1: J.append((r['id'], m, b, d, big))
m, h, p, o = E('m'), E('m', 40), E('p', 32), E('o', 32); m4 = E('m', 128)
with open(out, 'a', buffering=1) as f:
    for i, mv, b, d, big in sorted(J):
        if i % n != a or i in done: continue
        fen = F[i]; J2 = lambda x: [p.val(fen, 1000000, x), o.val(fen, 1000000, x)]
        r = {'id': i, 'm': mv, 'b': b, 'd1': d, 'big': big, 'j': {mv: J2(mv), b: J2(b)}}
        if big:
            r['noise'] = h.val(fen, 250000); r['m1'] = m4.val(fen, 1000000); r['m4'] = m4.val(fen, 4000000)
            for k in ('noise', 'm1', 'm4'):
                x = r[k][1]
                if x not in r['j']: r['j'][x] = J2(x)
            r['c'] = {x: m4.val(fen, 1000000, x) for x in {mv, b, r['m4'][1]}}
        f.write(json.dumps(r) + '\n')
