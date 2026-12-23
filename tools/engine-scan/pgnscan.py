"""Clock use and evaluation drops from fastchess PGNs. usage: pgnscan.py BASE INC file..."""
import re, sys, statistics as st, collections
def games(p):
    t = open(p).read()
    for g in re.split(r'(?=^\[Event )', t, flags=re.M):
        if '[Result' not in g: continue
        h = dict(re.findall(r'^\[(\w+) "(.*)"\]', g, flags=re.M))
        body = g.split('\n\n', 1)[1] if '\n\n' in g else ''
        body = re.sub(r'\s+', ' ', body)
        ms = []
        for m in re.finditer(r'(?:\d+\.+ )?([A-Za-z][^\s{]*) \{([^}]*)\}', body):
            c = m.group(2)
            k = re.match(r'([+-]?M?[\d.]+|[+-]M\d+)/(\d+) ([\d.]+)s', c)
            if not k:
                ms.append((m.group(1), None, 0, 0.0)); continue
            s = k.group(1)
            if 'M' in s: v = (100 if s[0] != '-' else -100)
            else: v = float(s)
            ms.append((m.group(1), v, int(k.group(2)), float(k.group(3))))
        yield h, ms
if __name__ == '__main__':
    base, inc = float(sys.argv[1]), float(sys.argv[2])
    U = collections.defaultdict(list); left = collections.defaultdict(list); used = collections.defaultdict(list)
    ratio = collections.defaultdict(list); byno = collections.defaultdict(lambda: collections.defaultdict(list))
    first = collections.defaultdict(list); term = collections.Counter(); wdl = collections.Counter(); low = collections.Counter(); n = 0
    dep = collections.defaultdict(lambda: collections.defaultdict(list))
    for f in sys.argv[3:]:
        for h, ms in games(f):
            n += 1; term[h.get('Termination')] += 1
            stm = 1 if ' b ' in h['FEN'] else 0
            names = [h['White'], h['Black']]
            r = {'1-0': 1, '0-1': 0, '1/2-1/2': .5}[h['Result']]
            wdl[r if h['White'].startswith('rust') else 1 - r] += 1
            clk = [base + inc] * 2; cnt = [0, 0]
            for i, (mv, v, d, t) in enumerate(ms):
                s = (i + stm) & 1; nm = 'rd' if names[s].startswith('rust') else 'opp'
                soft = min((clk[s]-.01)/20 + inc, (clk[s]-.01)/2)*1.07
                o = clk[1-s]; own = clk[s] + 20*inc; op = o + 20*inc
                if nm == 'rd': soft *= 1 + .25*(own-op)/(own+op)
                ratio[nm].append(t/soft); byno[nm][cnt[s]//10].append(t); dep[nm][cnt[s]//10].append(d)
                if cnt[s] == 0: first[nm].append(t/soft)
                cnt[s] += 1; clk[s] += inc - t
                if clk[s] < inc*2: low[nm] += 1
            for s in (0, 1):
                nm = 'rd' if names[s].startswith('rust') else 'opp'
                left[nm].append(clk[s]); used[nm].append(base + inc*(cnt[s]+1) - clk[s])
    print(n, 'games', dict(term), 'rustduck W/D/L', wdl[1], wdl[.5], wdl[0])
    for nm in ('rd', 'opp'):
        q = sorted(ratio[nm]); p = lambda x: round(q[int(x*(len(q)-1))], 2)
        print(nm, 'think/game %.1f' % st.mean(used[nm]), 'left med %.2f' % st.median(left[nm]), 't/soft pct 5,25,50,75,95,99,max', *[p(x) for x in (.05,.25,.5,.75,.95,.99,1)],
              'mean %.2f' % st.mean(q), 'first %.2f' % st.mean(first[nm]), 'moves', len(q), 'clock<2inc', low[nm])
        print('   by 10 moves: time', *['%.2f' % st.mean(byno[nm][k]) for k in sorted(byno[nm])[:9]], ' depth', *['%.1f' % st.median(dep[nm][k]) for k in sorted(dep[nm])[:9]])
