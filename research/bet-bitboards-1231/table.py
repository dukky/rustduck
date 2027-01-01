# table.py psq-0.txt : a circuit that reads only squares and the mover's kind, as plain tables in history units (log odds x 13000), rank 8 first
import sys
A = 0x0101010101010101; R = lambda r: 0xff << 8 * r
L = {76 + i: R(i) for i in range(7)}; L |= {83: A << 2 | A << 3 | A << 4 | A << 5, 84: A | A << 7, 85: 0x3c3c3c3c0000, 86: 0x55aa55aa55aa55aa}
to = [[0.0] * 64 for _ in range(6)]; fr = [0.0] * 64
for l in open(sys.argv[1]):
    v = l.split()
    if v[0] != "G": continue
    w, t, ins = float(v[1]), int(v[2]), [tuple(map(int, v[5 + 3 * j:8 + 3 * j])) for j in range(3)]
    at_from = any(p == 1 for _, _, p in ins)
    for k in range(6):
        for s in range(64):
            i = sum((int(a == k) if p == 2 else L[a] >> s & 1) << j for j, (a, _, p) in enumerate(ins))
            if t >> i & 1 and not (at_from and k): (fr if at_from else to[k])[s] += w
def show(n, t):
    m = sum(t) / 64; print(n, "(mean %+d taken off)" % (m * 13000))
    for r in range(7, -1, -1): print("  " + " ".join("%6d" % round((t[8 * r + f] - m) * 13000) for f in range(8)))
for k, n in enumerate("pawn knight bishop rook queen king".split()): show("to, " + n, to[k])
print("means by kind against the pawn:", [round((sum(t) - sum(to[0])) / 64 * 13000) for t in to]); show("from", fr)
