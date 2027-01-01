"""choose.py budget|frequent SIEVE.bin ACTIVE OUT.   choose.py short SIEVE.bin N OUT [MIN_Z]: the N facts with the largest gain -> ids.   choose.py picked PICK.tsv N OUT: the first N chosen ones -> ids."""
import struct, sys
mode, src, n, out = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
if mode == 'short':
    r = sorted(((2 * x[5] / x[2], x[0]) for x in struct.iter_unpack('<I7f', open(src, 'rb').read()) if x[5] > 0), reverse=True)
    ids = [i for _, i in r[:n]]
elif mode in ('budget', 'frequent'):
    # N = active facts a side: by gain for each case (or the most frequent ones) until so many are active; at most 75,040 rows
    r = [(2 * x[5] / x[2], x[1], x[0], x[6]) for x in struct.iter_unpack('<I7f', open(src, 'rb').read())]
    r = [x for x in r if x[0] > 0] if mode == 'budget' else r
    r.sort(key=lambda x: -x[0] / x[1] if mode == 'budget' else -x[1])
    ids, act, gain = [], 0.0, 0.0
    for g, c, i, cases in r:
        if len(ids) == 75040: break
        if act + c / cases > n: continue
        ids.append(i); act += c / cases; gain += g / cases
    print(f'{act:.1f} active a side, sum of single gains {gain:.3e}')
else: ids = [int(l.split('\t')[1]) for l in open(src).readlines()[1:n + 1]]
open(out, 'wb').write(b''.join(struct.pack('<I', i) for i in ids)); print(len(ids), 'ids ->', out)
