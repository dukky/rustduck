"""bar.py VERDICT: reads a table of table.py for one arm; the bar of section K: at least +0.4% on H8 and on V, both intervals above zero."""
import re, sys
r = {m[1]: (float(m[2]), float(m[3])) for m in re.finditer(r'^(H8|V) +\S+ +([+-][0-9.]+)% \[([+-][0-9.]+),', open(sys.argv[1]).read(), re.M)}
ok = len(r) == 2 and all(g >= 0.4 and lo > 0 for g, lo in r.values())
print(('GOES ON' if ok else 'STOPS HERE' if len(r) == 2 else 'FAILED: no table') + ': bar +0.4% on H8 and V, both intervals above 0;', r)
