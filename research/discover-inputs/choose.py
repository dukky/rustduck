"""choose.py short SIEVE.bin N OUT [MIN_Z]: the N facts with the largest gain -> ids.   choose.py picked PICK.tsv N OUT: the first N chosen ones -> ids."""
import struct, sys
mode, src, n, out = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
if mode == 'short':
    r = sorted(((2 * x[5] / x[2], x[0]) for x in struct.iter_unpack('<I7f', open(src, 'rb').read()) if x[5] > 0), reverse=True)
    ids = [i for _, i in r[:n]]
else: ids = [int(l.split('\t')[1]) for l in open(src).readlines()[1:n + 1]]
open(out, 'wb').write(b''.join(struct.pack('<I', i) for i in ids)); print(len(ids), 'ids ->', out)
