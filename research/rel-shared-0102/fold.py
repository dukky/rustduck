"""fold.py CHECKPOINT NET.rel LIMIT: is every row of the net's file round(255 x clamp(own row x hold-back + group row))? Relations are numbered and grouped here
from the written description, not by the trainer's code. Width 512, 906 pawn pairs, 1,024 columns. Every seventh relation and all pawn pairs."""
import array, math, struct, sys
ck, rel, lim = sys.argv[1], sys.argv[2], int(sys.argv[3]); W, PP, H = 512, 906, 1024
def steps(k, s):
    f, r = s % 8, s // 8
    for t in range(64):
        x, y = t % 8 - f, t // 8 - r; ax, ay = abs(x), abs(y)
        diag, line = ax == ay > 0, (ax == 0) != (ay == 0)
        if [ax == 1 and y == 1 and 0 < r < 7, ax * ay == 2, diag, line, diag or line, max(ax, ay) == 1, ax == 1 and y == -1 and 0 < r < 7][k]: yield t, x, y
# Order of the rows: own pieces, then the other side's (pawns go down); pawn to king, square, target; then the victim's side and kind (no king).
key = []
for side in (0, 1):
    for k in range(6):
        for s in range(64):
            for t, x, y in steps(6 if side and k == 0 else k, s):
                key += [(side, k, victim, y, x) for victim in range(10)]
FULL = len(key); assert FULL == 75040
name = {g: i for i, g in enumerate(sorted(set(key)))}; of = [name[g] for g in key]; G = len(name)
def floats(f, at, n):
    f.seek(at); a = array.array('f'); a.fromfile(f, n); return a
f = open(ck, 'rb'); f.seek(0, 2); n = (f.tell() - 40) // 12; own = n - 768 * H - (FULL + PP) * W
z = open(ck + '.shared', 'rb'); head = z.read(72); assert head[:8] == b'RELSHR01'
seen, wd, full, g, step, lr, mean, pull = struct.unpack('<8Q', head[8:]); fl = lambda x: struct.unpack('<f', struct.pack('<I', x))[0]; lr, pull = fl(lr), fl(pull)
assert (wd, full, g) == (W, FULL, G), (wd, full, g, G)
gw = floats(z, 72, G * W); z.seek(72 + 12 * G * W + 8 * G); cnt = array.array('I'); cnt.fromfile(z, FULL); last = array.array('I'); last.fromfile(z, FULL)
net = array.array('h'); net.frombytes(open(rel, 'rb').read()); assert len(net) == (FULL + PP) * W
c = lim / 255; off = worst = most = top = never = held = sums = tested = 0; row = lambda part, r: floats(f, 40 + 4 * (part * n + own + r * W), W)
for r in list(range(0, FULL, 7)) + list(range(FULL, FULL + PP)):
    w, out = row(0, r), net[r * W:(r + 1) * W]; tested += W
    if r < FULL and cnt[r]:
        v = row(2, r); keep = 1.0
        if pull: keep = math.exp(-lr * pull * (step - last[r]) / (math.sqrt(sum(v) / W / (1 - 0.999 ** cnt[r])) + 1e-8)); held += keep < 0.999
        s = gw[of[r] * W:(of[r] + 1) * W]; w = [a * keep + b for a, b in zip(w, s)]; sums += sum(abs(b) > 0.5 / 255 for b in s)
    else: never += r < FULL
    for a, b in zip(w, out):
        x = max(-c, min(c, a)) * 255; d = abs(x - b); worst = max(worst, d); off += d > 0.5 + 1e-3; top += abs(b) == lim; most = max(most, abs(b))
print(f'FOLD {tested} values of {G} groups: {off} are not the rounded sum (largest distance {worst:.4f}, half a unit is rounding); {top} at the limit, largest {most}; {sums} changed by the group row, {held} rows held back at the end, {never} relations never seen; batches {step}')
sys.exit(off > 0 or most > lim or top < 1000 or sums < 1000)
