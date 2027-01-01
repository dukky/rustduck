"""fold.py NET OUT [H AT C]: takes a net trained with --fac 1 --fac-plain (NET, NET.fac) and adds the extra linear part to the ordinary piece rows of every king bucket,
on the same lanes, in whole numbers of 1/255. Writes OUT.full.bin (16 bits, nothing cut) and OUT.clip.bin (cut to +-127, as the engine's bytes need), and their .rel.
Prints how much is cut. Both are then ordinary nets, scored without --fac."""
import array, os, shutil, sys
net, out = sys.argv[1:3]; H, AT, C = [int(x) for x in sys.argv[3:6]] if len(sys.argv) > 3 else (256, 64, 32); KB, IN = 8, 768
w = array.array('h', open(net, 'rb').read()); f = array.array('b', open(net + '.fac', 'rb').read()); assert sys.byteorder == 'little' and len(f) == IN * 4 * C
cols = [half * H // 2 + AT + i for half in (0, 1) for i in range(C)]
cut = [0] * 64; n = over = 0; most = 0; lost = total = 0; clip = None
full = array.array('h', w); clip = array.array('h', w)
for k in range(KB):
    for m in range(IN):
        row = (k * IN + m) * H
        for l, c in enumerate(cols):
            x = w[row + c] + f[m * 4 * C + l] + f[m * 4 * C + 2 * C + l]; y = max(-127, min(127, x))
            full[row + c] = x; clip[row + c] = y; n += 1; over += x != y; most = max(most, abs(x)); lost += abs(x - y); total += abs(x)
print(f'{n} numbers, {100 * over / n:.2f}% beyond a byte, largest {most}, {100 * lost / total:.2f}% of their sum of sizes cut')
for name, v in (('full', full), ('clip', clip)):
    open(f'{out}.{name}.bin', 'wb').write(v.tobytes()); shutil.copyfile(net + '.rel', f'{out}.{name}.bin.rel')
