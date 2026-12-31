"""vshadow.py COMBOS ENGINE_DIR: as shadow.py, for families (`wide`: four lines each, one per kind of piece): eight boards in one register all the way, plain Rust arrays that the compiler
turns into AVX2 or AVX-512 (VPTERNLOG, VPOPCNTQ). Prints the gates and the longest chain of the masks, two-input and three-input."""
import sys, re
L = [l.split() for l in open(sys.argv[1]) if l.strip() and l[0] != '#']; R = sys.argv[2]; assert len(L) % 4 == 0
KX, KY = ['XN', 'XB', 'XR', 'XQ'], ['YN', 'YB', 'YR', 'YQ']; F = []
for i in range(0, len(L), 4):
    w = []
    for q in zip(*L[i:i + 4]):
        b = [t.lstrip('!') for t in q]
        if len(set(q)) == 1: w.append(q[0])
        elif b == KX: w.append(q[0].replace('XN', 'XF'))
        elif b == KY: w.append(q[0].replace('YN', 'YF'))
        else: raise SystemExit(f'no family: {q}')
    F.append(w)
gates = [0, 0]
def ex(w):  # -> expression, depth2, depth3
    e, ds, dt, lits = [], [], [], 0
    while w:
        t = w.pop(0)
        if t == ']': break
        n = '!' if t[0] == '!' else ''; t = t.lstrip('!')
        if t.endswith('['):
            x, a, b = ex(w); k = {'U': 1, 'D': 1, 'S': 5, 'K': 9, 'N': 15}[t[0]]; h = {'U': 1, 'D': 1, 'S': 3, 'K': 6, 'N': 6}[t[0]]; gates[0] += k; gates[1] += max(1, k * 2 // 3); e.append(f'{n}step_{t[0].lower()}({x})'); ds.append(a + h); dt.append(b + max(1, h - 1))
        else: e.append(n + NAMES.get(t, t.lower())); ds.append(0); dt.append(0)
    m = len(e); import math
    gates[0] += m - 1; gates[1] += math.ceil((m - 1) / 2)
    return '(' + ' & '.join(e) + ')', max(ds) + math.ceil(math.log2(m)) if m > 1 else max(ds), max(dt) + math.ceil(math.log(m, 3)) if m > 1 else max(dt)
NAMES = {'Xp': 'xpawns', 'Yp': 'ypawns'}
S = [' '.join(f) for f in F]; used = {t.lstrip('!') for f in F for t in f if t[-1] not in '[]'}; X = [ex(list(f)) for f in F]; G = len(F)
print(f'{G} families, {8 * G} boards; gates on registers of 8: {gates[0]} of two inputs, about {gates[1]} of three; longest chain {max(x[1] for x in X)} / {max(x[2] for x in X)}'); print('\n'.join(S))
# scalar literals as pairs [X white, X black turned]
P = {'XP': 'pp(|c| s[c].f[0])', 'XK': 'pp(|c| s[c].f[5])', 'Xmin': 'pp(|c| s[c].f[1] | s[c].f[2])', 'Xall': 'pp(|c| s[c].all)', 'X2': 'pp(|c| s[c].two)', 'XN': 'pp(|c| s[c].f[1])', 'XB': 'pp(|c| s[c].f[2])', 'XR': 'pp(|c| s[c].f[3])', 'XQ': 'pp(|c| s[c].f[4])',
     'E': 'pp(|_| !occ)', 'Xocc': 'pp(|c| b.occ[c])', 'Xp': 'xm', 'Yp': 'ym', 'Kn': 'pp(|c| knight_attacks(k[c ^ 1]))', 'Kb': 'pp(|c| bishop_attacks(k[c ^ 1], occ))', 'Kr': 'pp(|c| rook_attacks(k[c ^ 1], occ))', 'Rays': 'pp(|c| bishop_attacks(k[c ^ 1], 0) | rook_attacks(k[c ^ 1], 0))',
     'Xspan': 'm(xm, |x| fill_n(side1(x << 8)))', 'Yspan': 'm(ym, |x| fill_s(side1(x >> 8)))', 'Xpass': '[0, 1].map(|i| fill_n(xm[i] & !{ let f = fill_s(ym[i]) >> 8; f | side1(f) }) << 8)', 'Ypass': '[0, 1].map(|i| fill_s(ym[i] & !{ let f = fill_n(xm[i]) << 8; f | side1(f) }) >> 8)',
     'XnoPF': 'm(xm, |x| !fill_n(fill_s(x)))', 'YnoPF': 'm(ym, |x| !fill_n(fill_s(x)))', 'Xpush': '[0, 1].map(|i| side1((xm[i] << 8 & e_[i]) << 8))', 'Ypush': '[0, 1].map(|i| side1((ym[i] >> 8 & e_[i]) >> 8))',
     'Xover': 'pp(|c| over(&s[c], &s[c ^ 1], b.occ[c], b.pieces[c][5]))', 'Yover': 'pp(|c| over(&s[c ^ 1], &s[c], b.occ[c ^ 1], b.pieces[c ^ 1][5]))'}
for k in ('YP', 'YK', 'Ymin', 'Yall', 'Y2', 'YN', 'YB', 'YR', 'YQ', 'Yocc'): P[k] = P['X' + k[1:]].replace('[c]', '[c ^ 1]')
o = ''
for u in sorted(used):
    n = NAMES.get(u, u.lower())
    if u == 'XF': o += '    let xf = V([1, 2, 3, 4, 9, 10, 11, 12].map(|i| if i < 8 { s[0].f[i] } else { s[1].f[i - 8].swap_bytes() }));\n'
    elif u == 'YF': o += '    let yf = V([1, 2, 3, 4, 9, 10, 11, 12].map(|i| if i < 8 { s[1].f[i] } else { s[0].f[i - 8].swap_bytes() }));\n'
    else: o += f'    let {n} = V::two({P[u]});\n'
each = 'each[s][n[s] & 15] = a; n[s] += 1;' if used & {'Xover', 'Yover'} else ''
code = open(__file__).read().split("'''RUST\n")[1].split("\nRUST'''")[0].replace('@G', str(G)).replace('@EACH', each).replace('@LITS', o).replace('@MASKS', '[' + ', '.join(x[0] for x in X) + ']')
open(R + '/src/dest.rs', 'w').write(code)
import subprocess, os
subprocess.check_call([sys.executable, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'hook.py'), R])
_ = '''RUST
//! Shadow of bet 5, families of eight boards.
#![allow(unused_variables, unused_assignments, dead_code)]
use crate::bitboard::{bishop_attacks, knight_attacks, king_attacks, rook_attacks, BoardBB};
const A: u64 = 0x0101_0101_0101_0101; const H: u64 = A << 7; const G: usize = @G;
/// 1: only the unions of reach; 2: with masks and regions; 3: with counts; 4: all, with the product.
const LEVEL: u8 = match option_env!("LEVEL") { Some(x) => x.as_bytes()[0] - 48, None => 4 };
static NEAR: [u64; 64] = { let mut t = [0; 64]; let mut i = 0; while i < 64 { let mut j = 0; while j < 64 { let (f, r) = ((i % 8) as i32 - (j % 8) as i32, (i / 8) as i32 - (j / 8) as i32); if f.abs() < 3 && r.abs() < 3 { t[i] |= 1 << j } j += 1 } i += 1 } t };
pub const ON: bool = matches!(option_env!("DEST"), Some(x) if x.as_bytes()[0] == b'1');
#[derive(Clone, Copy)] #[repr(align(64))] struct V([u64; 8]);
impl V { #[inline(always)] fn two(x: [u64; 2]) -> V { V([x[0], x[0], x[0], x[0], x[1], x[1], x[1], x[1]]) } #[inline(always)] fn m(self, f: impl Fn(u64) -> u64) -> V { let mut o = self; for x in &mut o.0 { *x = f(*x) } o } }
impl std::ops::BitAnd for V { type Output = V; #[inline(always)] fn bitand(self, b: V) -> V { let mut o = self; for i in 0..8 { o.0[i] &= b.0[i] } o } }
impl std::ops::BitOr for V { type Output = V; #[inline(always)] fn bitor(self, b: V) -> V { let mut o = self; for i in 0..8 { o.0[i] |= b.0[i] } o } }
impl std::ops::Not for V { type Output = V; #[inline(always)] fn not(self) -> V { self.m(|x| !x) } }
#[inline(always)] fn side1(b: u64) -> u64 { (b & !A) >> 1 | (b & !H) << 1 }
#[inline(always)] fn fill_n(mut b: u64) -> u64 { b |= b << 8; b |= b << 16; b | b << 32 }
#[inline(always)] fn fill_s(mut b: u64) -> u64 { b |= b >> 8; b |= b >> 16; b | b >> 32 }
#[inline(always)] fn king(b: u64) -> u64 { let h = side1(b); let r = h | b; h | r << 8 | r >> 8 }
#[inline(always)] fn step_u(v: V) -> V { v.m(|b| b << 8) }
#[inline(always)] fn step_d(v: V) -> V { v.m(|b| b >> 8) }
#[inline(always)] fn step_s(v: V) -> V { v.m(side1) }
#[inline(always)] fn step_k(v: V) -> V { v.m(king) }
#[inline(always)] fn step_n(v: V) -> V { v.m(|b| { let h1 = side1(b); let h2 = (b & !(A | A << 1)) >> 2 | (b & !(H | H >> 1)) << 2; h1 << 16 | h1 >> 16 | h2 << 8 | h2 >> 8 }) }
#[inline(always)] fn m(x: [u64; 2], f: impl Fn(u64) -> u64) -> [u64; 2] { [f(x[0]), f(x[1])] }
#[derive(Clone, Copy)] struct S { f: [u64; 6], all: u64, two: u64, each: [u64; 16], n: usize }
/// Both sides' reach by kind, in one loop over all men but the pawns: one branch to guess, not ten.
#[inline(always)] fn attacks(b: &BoardBB, att: &[u64; 64], codes: &[u8; 64]) -> [S; 2] {
    let pawn = |u: u64| ((u & !A) >> 1, (u & !H) << 1); let (w, k) = (pawn(b.pieces[0][0] << 8), pawn(b.pieces[1][0] >> 8));
    let mut f = [0u64; 16]; let mut all = [w.0 | w.1, k.0 | k.1]; let mut two = [w.0 & w.1, k.0 & k.1]; f[0] = all[0]; f[8] = all[1]; let (mut each, mut n) = ([[0u64; 16]; 2], [0usize; 2]);
    let mut x = (b.occ[0] | b.occ[1]) & !(b.pieces[0][0] | b.pieces[1][0]);
    while x != 0 { let q = x.trailing_zeros() as usize & 63; x &= x - 1; let (a, c) = (att[q], codes[q] as usize & 15); let s = c >> 3; f[c] |= a; two[s] |= all[s] & a; all[s] |= a; @EACH }
    [0, 1].map(|s| S { f: std::array::from_fn(|i| f[8 * s + i]), all: all[s], two: two[s], each: each[s], n: n[s] })
}
#[inline(always)] fn over(s: &S, o: &S, occ: u64, k: u64) -> u64 { let once = s.all & !s.two; let duty = once & o.all & (occ & !k | king(k)); s.each[..s.n & 15].iter().fold(0, |m, a| { let d = a & duty; m | a & once & ((d & d.wrapping_sub(1) != 0) as u64).wrapping_neg() }) }
#[repr(align(64))] struct Al<T>(T);
static ROWS: Al<[i8; 1024 * G]> = Al([1; 1024 * G]);
#[inline(never)]
pub unsafe fn shadow(b: &BoardBB, att: &[u64; 64], codes: &[u8; 64], black: bool) {
    let occ = b.occ[0] | b.occ[1]; let s = attacks(b, att, codes);
    if LEVEL < 2 { std::hint::black_box(&s); return }
    let k = [0, 1].map(|c| b.pieces[c][5].trailing_zeros() as usize & 63);
    #[inline(always)] fn pp(f: impl Fn(usize) -> u64) -> [u64; 2] { [f(0), f(1).swap_bytes()] }
    let (xm, ym, e_) = (pp(|c| b.pieces[c][0]), pp(|c| b.pieces[c ^ 1][0]), pp(|_| !occ));
@LITS    let m_: [V; G] = @MASKS;
    let near = |c: usize| NEAR[k[c]];
    let (zy, zx) = (V::two(pp(|c| near(c ^ 1))), V::two(pp(near))); let zx = zx & !zy; let rest = !(zy | zx);
    let c = V([A << 2 | A << 3 | A << 4 | A << 5; 8]); let far = V([!0u64 << 32; 8]);
    let r = [zy, zx, rest & far & c, rest & far & !c, rest & !far & c, rest & !far & !c];
    if LEVEL < 3 { std::hint::black_box((&m_, &r)); return }
    let mut n = Al([V([0; 8]); G]);
    for g in 0..G { let mut t = V([0; 8]); for i in 0..6 { let q = (m_[g] & r[i]).m(|x| x.count_ones() as u64); t = t | q.m(|x| x << 8 * i) } n.0[g] = t }
    if LEVEL < 4 { std::hint::black_box(&n); return }
    let _ = black; // the side to move takes one of two copies of the weights: no cost
    use std::arch::x86_64::*;
    unsafe {
        let q = n.0.as_ptr() as *const i32; let w = ROWS.0.as_ptr();
        #[cfg(target_feature = "avx512vnni")]
        { let mut z = [_mm512_setzero_si512(); 4]; for i in 0..4 * G { for j in 0..4 { z[j] = _mm512_dpbusd_epi32(z[j], _mm512_set1_epi32(q.add(4 * i + j).read()), _mm512_load_si512(w.add(64 * (4 * i + j)) as *const _)) } }
          std::hint::black_box(_mm512_add_epi32(_mm512_add_epi32(z[0], z[1]), _mm512_add_epi32(z[2], z[3]))); }
        #[cfg(not(target_feature = "avx512vnni"))]
        { let one = _mm256_set1_epi16(1); let mut z = [_mm256_setzero_si256(); 2];
          for i in 0..8 * G { let (a, b) = (_mm256_set1_epi32(q.add(2 * i).read()), _mm256_set1_epi32(q.add(2 * i + 1).read())); for j in 0..2 { let l = |k: usize| _mm256_load_si256(w.add(128 * i + 64 * k + 32 * j) as *const __m256i);
              let t = _mm256_adds_epi16(_mm256_maddubs_epi16(a, l(0)), _mm256_maddubs_epi16(b, l(1))); z[j] = _mm256_add_epi32(z[j], _mm256_madd_epi16(t, one)) } }
          std::hint::black_box(_mm256_add_epi32(z[0], z[1])); }
    }
}
RUST'''
