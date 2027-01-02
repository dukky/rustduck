"""leads.py REV-DATA: exit 0 if, at 100 million (seed 1), lines12x10 has a smaller loss than the base and every control on both H3 and V; prints the gains over the base in percent."""
import sys
t = {l.split('\t')[0]: [float(x) for x in l.split('\t')[5:7]] for l in open(f'runs/{sys.argv[1]}/results.tsv') if l.split('\t')[1:3] == ['1', '100']}
print({a: [round(100 * (1 - x / b), 2) for x, b in zip(v, t['base'])] for a, v in t.items()})
me = t['lines12x10']; rest = [t[a] for a in ('base', 'lanes64x3', 'twins12x10', 'flat32x10')]
sys.exit(not all(m < r for v in rest for m, r in zip(me, v)))
