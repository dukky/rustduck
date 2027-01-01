"""sub.py NET LIST SUBLIST OUT: the net with its rows of all pairs (list LIST) cut down to SUBLIST, as OUT.bin, OUT.bin.rel, OUT.bin.ap."""
import array, shutil, sys
net, big, small, out = sys.argv[1:]; I = lambda p: array.array('I', open(p, 'rb').read()); a, b = I(big), I(small); w = open(net + '.ap', 'rb').read(); n = len(w) // len(a); at = {x: i for i, x in enumerate(a)}
open(out + '.bin.ap', 'wb').write(b''.join(w[at[x] * n:(at[x] + 1) * n] for x in b))
for e in ('', '.rel'): shutil.copyfile(net + e, out + '.bin' + e)
