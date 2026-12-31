"""rescore.py FILES: write the frozen forecast into candidates made before it existed"""
import sys, json, forecast
F = forecast.load()
for f in sys.argv[1:]:
    o = []
    for l in open(f):
        r = json.loads(l)
        if 'sig' in r: r['p'] = round(F(r['sig']), 5)
        o.append(json.dumps(r))
    open(f, 'w').write('\n'.join(o) + '\n')
