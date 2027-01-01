# gen.py CIRCUIT.txt OUT.rs : writes a circuit for quiet moves as plain Rust: literals that it reads, gates in 64-bit logic, weights added to 64 squares at once.
import re, sys
src = open(__file__.rsplit('/', 1)[0] + "/lab/src/board.rs").read()
N = re.findall(r'"([^"]+)"', src[src.index('NAMES: &'):src.index('pub const L:')])
base, G = None, []
for l in open(sys.argv[1]):
    v = l.split()
    if v[0] == "B": base = [float(x) for x in v[1:]]
    if v[0] == "G": G.append((float(v[1]), int(v[2]), [tuple(map(int, v[5 + 3 * j:8 + 3 * j])) for j in range(3)]))
# how to get each literal, in the frame where the mover goes up; a[] = own men by kind, b[] = theirs, occ, ka, kb
D = dict(XP="pu(a[0])", XK="king_attacks(ka)", YP="pd(b[0])", YK="king_attacks(kb)", Xmin="XN | XB", Ymin="YN | YB",
  Xpc="a[1] | a[2] | a[3] | a[4]", Xmen="oa", Ypc="b[1] | b[2] | b[3] | b[4]", Ymen="ob", Empty="!occ", Xspan="up(pu(a[0]))", Yspan="down(pd(b[0]))",
  Xpassed="{ let f = down(b[0]) >> 8; a[0] & !(f | (f & !A) >> 1 | (f & !H) << 1) }", Ypassed="{ let f = up(a[0]) << 8; b[0] & !(f | (f & !A) >> 1 | (f & !H) << 1) }",
  Xpass="up(Xpassed) << 8", Ypass="down(Ypassed) >> 8", XnoPF="!up(down(a[0]))", YnoPF="!up(down(b[0]))", Xpush="pu(a[0] << 8 & !occ)", Ypush="pd(b[0] >> 8 & !occ)",
  Kp="pd(1 << kb)", Kn="knight_attacks(kb)", Kb="bishop_attacks(kb, occ)", Kr="rook_attacks(kb, occ)", Rays="empty_bishop(kb) | empty_rook(kb)",
  Qn="each(b[4], |s| knight_attacks(s))", Qb="each(b[4], |s| bishop_attacks(s, occ))", Qr="each(b[4], |s| rook_attacks(s, occ))", Rn="each(b[3], |s| knight_attacks(s))", Rb="each(b[3], |s| bishop_attacks(s, occ))",
  Un="each(Yloose & !b[0], |s| knight_attacks(s))", Ub="each(Yloose & !b[0], |s| bishop_attacks(s, occ))", Ur="each(Yloose & !b[0], |s| rook_attacks(s, occ))", PonPc="pd(b[1] | b[2] | b[3] | b[4])",
  xKn="knight_attacks(ka)", xKb="bishop_attacks(ka, occ)", xKr="rook_attacks(ka, occ)",
  Xhang="(a[1] | a[2]) & YP | a[3] & (YP | YN | YB) | a[4] & (YP | YN | YB | YR)", Yhang="(b[1] | b[2]) & XP | b[3] & (XP | XN | XB) | b[4] & (XP | XN | XB | XR)",
  Xloose="oa & !Xall & !a[5]", Yloose="ob & !Yall & !b[5]", Kzone="{ let r = king_attacks(kb) | 1 << kb; spread(r) }", xKzone="{ let r = king_attacks(ka) | 1 << ka; spread(r) }",
  cfiles="0x3c3c_3c3c_3c3c_3c3c", edge="A | H", mid="0x0000_3c3c_3c3c_0000", light="0x55aa_55aa_55aa_55aa", Kside="{ let f = A << (kb % 8); f | (f & !A) >> 1 | (f & !H) << 1 }",
  XQgone="if a[4] == 0 { !0 } else { 0 }", YQgone="if b[4] == 0 { !0 } else { 0 }", N2K="each(knight_attacks(kb), |s| knight_attacks(s))", YN2K="each(knight_attacks(ka), |s| knight_attacks(s))",
  Last="last", LastFrom="lfrom", LastNear="if last != 0 { king_attacks(last.trailing_zeros() as usize) } else { 0 }", LastHits="hits(&b, last, occ)",
  Xpin="between(ka, oa, occ, b[2] | b[4], b[3] | b[4])", Ypin="between(kb, ob, occ, a[2] | a[4], a[3] | a[4])", Xdisc="between(kb, oa, occ, a[2] | a[4], a[3] | a[4])", XdiscQ="each(b[4], |s| between(s, oa, occ, a[2] | a[4], a[3] | a[4]))",
  Xbat="each(a[3] | a[4], |s| rook_attacks(s, occ)) & each(a[3] | a[4] | a[2], |s| rook_attacks(s, occ & !(a[3] | a[4])))")
for i, k in enumerate("pnbrqk"): D["X" + k] = "a[%d]" % i; D["Y" + k] = "b[%d]" % i
for i in range(7): D["r%d" % (i + 1)] = "0xffu64 << %d" % (8 * i)
SIDE = {"X": "XN XB XR XQ Xall X2".split(), "Y": "YN YB YR YQ Yall Y2".split()}
assert not {"Xover", "Yover"} & {N[i[0]] for g in G for i in g[2] if i[2] != 2}, "over is too dear to be written out"
order, seen = [], set()
def need(n):
    if n in seen: return
    for s in "XY":
        if n in SIDE[s]: need("side" + s); seen.add(n); return
    seen.add(n)
    if not n.startswith("side"):
        for m in re.findall(r"\b[XY][A-Za-z0-9]+\b", D[n]): need(m)
    order.append(n)
for g in G:
    for (l, _, p) in g[2]:
        if p != 2: need(N[l])
def table(t, v):  # a table of two or three inputs as an expression
    k = len(v)
    if t == 0: return "0"
    if t == (1 << (1 << k)) - 1: return "!0"
    h = 1 << (k - 1); lo, hi = t & ((1 << h) - 1), t >> h; x = v[-1]
    if k == 1: return x if t == 2 else "!" + x
    if lo == hi: return table(lo, v[:-1])
    a, b = table(hi, v[:-1]), table(lo, v[:-1])
    if b == "0": return "(%s & %s)" % (x, a)
    if a == "0": return "(!%s & %s)" % (x, b)
    if a == "!0": return "(%s | %s)" % (x, b)
    if b == "!0": return "(!%s | %s)" % (x, a)
    if (lo ^ hi) == (1 << h) - 1: return "(%s ^ %s)" % (x, b)
    return "((%s & %s) | (!%s & %s))" % (x, a, x, b)
U = 16.0; body, sums, n = [], [], [0, 0]
def add(tab, w, e):
    q = max(-127, min(127, round(w * U)))
    if tab >= 6 and e == "!0": return  # the same for every move
    if e != "0" and q: body.append("        t.add(%s, %d, %s);" % (tab, q, e)); n[0] += 1
for w, t, ins in G:
    ks = [j for j, i in enumerate(ins) if i[2] == 2]
    names = ["l" + N[i[0]] if i[2] != 2 else None for i in ins]
    if not ks: add(7 if ins[0][2] == 1 else 6, w, table(t, names)); continue
    free = [p for p in range(3) if p not in ks]; oth = [names[p] for p in free]
    def cof(on):  # the table of the free inputs while the mover is of kind input `on` (None: of none of them)
        r = 0
        for c in range(1 << len(free)):
            full = sum((c >> n & 1) << p for n, p in enumerate(free)) | (0 if on is None else 1 << on); r |= (t >> full & 1) << c
        return r
    t0 = cof(None); add(6, w, table(t0, oth))
    for j in ks: t1 = cof(j); add(ins[j][0], w, table(t1 & ~t0, oth)); add(ins[j][0], -w, table(t0 & ~t1, oth))
out = ["// Written by research/bet-bitboards-1231/gen.py from %s: %d gates, %d additions." % (sys.argv[1].split('/')[-1], len(G), n[0]),
 "use super::*;", "pub(in crate::search) const BASE: [f32; 7] = %s;" % [round(x, 5) for x in base[:7]], "pub(in crate::search) const UNIT: f32 = %.1f;" % U,
 "#[allow(non_snake_case, unused_variables, unused_mut)]\n#[inline(never)]\npub(super) fn fill(p: &[[u64; 6]; 2], us: usize, prev: Option<Move>, t: &mut Tables) {",
 "        let f = us == 1; let turn = |m: u64| if f { m.swap_bytes() } else { m };\n        let (a, b) = (p[us].map(turn), p[1 - us].map(turn));",
 "        let (oa, ob) = (a.iter().fold(0, |m, v| m | v), b.iter().fold(0, |m, v| m | v)); let occ = oa | ob; let (ka, kb) = (a[5].trailing_zeros() as usize & 63, b[5].trailing_zeros() as usize & 63);",
 "        let x = if f { 56 } else { 0 }; let (last, lfrom) = prev.map_or((0u64, 0u64), |m| (1 << (m.to() ^ x), 1 << (m.from() ^ x)));"]
for o in order:
    if o.startswith("side"):
        s = o[4]; m = "a" if s == "X" else "b"
        out.append("        let [l%sN, l%sB, l%sR, l%sQ, l%sall, l%s2] = side(&%s, occ, %s);" % (s, s, s, s, s, s, m, "true" if s == "X" else "false"))
    else: out.append("        let l%s: u64 = %s;" % (o, re.sub(r"\b([XY][A-Za-z0-9]+)\b", r"l\1", D[o])))
out += body + ["}"]
open(sys.argv[2], "w").write("\n".join(out) + "\n")
print(len(G), "gates,", n[0], "additions, literals:", " ".join(order))
