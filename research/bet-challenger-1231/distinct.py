"""distinct.py: load(file) -> (candidates with index 'i', flagged ones marked 'dist' when not a repeat of the same wrong and better move within 8 plies of the same line, waste by game)"""
import json
def load(f):
    R = []; W = {}; last = {}
    for i, l in enumerate(open(f)):
        try: r = json.loads(l)
        except ValueError: continue
        if 'waste' in r: W[r['g']] = W.get(r['g'], 0) + r['waste']; continue
        r['i'] = i; R.append(r)
        if r.get('d', 0) >= .05:
            k = (r['g'], r['m'], r['b']); r['dist'] = k not in last or abs(r['ply'] - last[k]) > 8; last[k] = r['ply']
    return R, W
