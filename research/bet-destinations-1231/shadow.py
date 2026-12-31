"""shadow.py COMBOS ENGINE_DIR: writes src/dest.rs with these combinations compiled to bitboard code and calls it at every evaluation of the net (result thrown away).
Built with DEST=0 in the environment the call is there but skipped, so both binaries have the same code but for one constant."""
import sys, re
C = [l.strip() for l in open(sys.argv[1]) if l.strip() and l[0] != '#']; R = sys.argv[2]
def ex(w):  # words -> expression
    e = []
    while w:
        t = w.pop(0)
        if t == ']': break
        n = '!' if t[0] == '!' else ''; t = t.lstrip('!')
        e.append(f'{n}step_{t[0].lower()}::<W>({ex(w)})' if t.endswith('[') else f'{n}{t.lower()}')
    return '(' + ' & '.join(e) + ')'
masks = [ex(c.split()) for c in C]
while len(masks) % 4: masks.append('0')
G = len(masks) // 4 * 2
open(R + '/src/dest.rs', 'w').write('''//! Shadow of bet 5: masks over destinations, their counts by region and a product with 16 rows of weights.
#![allow(unused_variables, unused_assignments, non_snake_case)]
use crate::bitboard::{bishop_attacks, rook_attacks, king_attacks, knight_attacks, BoardBB};
const A: u64 = 0x0101_0101_0101_0101; const H: u64 = A << 7;
pub const ON: bool = matches!(option_env!("DEST"), Some(x) if x.as_bytes()[0] == b'1');
const G: usize = %d; // vectors of four masks
#[inline(always)] fn side1(b: u64) -> u64 { (b & !A) >> 1 | (b & !H) << 1 }
#[inline(always)] fn up<const W: bool>(b: u64) -> u64 { if W { b << 8 } else { b >> 8 } }
#[inline(always)] fn fill_n(mut b: u64) -> u64 { b |= b << 8; b |= b << 16; b | b << 32 }
#[inline(always)] fn fill_s(mut b: u64) -> u64 { b |= b >> 8; b |= b >> 16; b | b >> 32 }
#[inline(always)] fn fill<const W: bool>(b: u64) -> u64 { if W { fill_n(b) } else { fill_s(b) } }
#[inline(always)] fn step_u<const W: bool>(b: u64) -> u64 { up::<W>(b) }
#[inline(always)] fn step_d<const W: bool>(b: u64) -> u64 { if W { b >> 8 } else { b << 8 } }
#[inline(always)] fn step_s<const W: bool>(b: u64) -> u64 { side1(b) }
#[inline(always)] fn step_k<const W: bool>(b: u64) -> u64 { let h = side1(b); let r = h | b; h | r << 8 | r >> 8 }
#[inline(always)] fn step_n<const W: bool>(b: u64) -> u64 { let h1 = side1(b); let h2 = (b & !(A | A << 1)) >> 2 | (b & !(H | H >> 1)) << 2; h1 << 16 | h1 >> 16 | h2 << 8 | h2 >> 8 }
struct S { f: [u64; 6], all: u64, two: u64, each: [u64; 16], n: usize }
#[inline(always)] fn attacks<const W: bool>(p: &[u64; 6], att: &[u64; 64]) -> S {
    let u = up::<W>(p[0]); let (l, r) = ((u & !A) >> 1, (u & !H) << 1);
    let mut s = S { f: [l | r, 0, 0, 0, 0, 0], all: l | r, two: l & r, each: [0; 16], n: 0 };
    for k in 1..6 { let mut x = p[k]; while x != 0 { let a = att[x.trailing_zeros() as usize & 63]; x &= x - 1; s.two |= s.all & a; s.all |= a; s.f[k] |= a; %s } }
    s
}
#[inline(always)] fn over(s: &S, o: &S, occ: u64, k: u64) -> u64 {
    let once = s.all & !s.two; let duty = once & o.all & (occ & !k | step_k::<true>(k));
    s.each[..s.n & 15].iter().fold(0, |m, a| { let d = a & duty; m | a & once & ((d & d.wrapping_sub(1) != 0) as u64).wrapping_neg() })
}
#[inline(always)] fn masks<const W: bool>(a: &[u64; 6], b: &[u64; 6], oa: u64, ob: u64, s: &S, o: &S, out: &mut [u64]) -> [u64; 6] {
    let occ = oa | ob; let (qa, qb) = (a[5].trailing_zeros() as usize & 63, b[5].trailing_zeros() as usize & 63);
    let ([xp_, xn_, xb_, xr_, xq_, xk_], [yp_, yn_, yb_, yr_, yq_, yk_]) = (s.f, o.f);
''' % (G, 's.each[s.n & 15] = a; s.n += 1;' if any('over' in m for m in masks) else ''))
need = '''XP=xp_|XN=xn_|XB=xb_|XR=xr_|XQ=xq_|XK=xk_|Xmin=xn_ + xb_|Xall=s.all|X2=s.two|YP=yp_|YN=yn_|YB=yb_|YR=yr_|YQ=yq_|YK=yk_|Ymin=yn_ + yb_|Yall=o.all|Y2=o.two|E=!occ|Xocc=oa|Yocc=ob|Xp=a[0]|Yp=b[0]
Xspan=fill::<W>(side1(up::<W>(a[0])))|Yspan=if W { fill_s(side1(b[0] >> 8)) } else { fill_n(side1(b[0] << 8)) }|Kn=knight_attacks(qb)|Kb=bishop_attacks(qb, occ)|Kr=rook_attacks(qb, occ)|Rays=bishop_attacks(qb, 0) + rook_attacks(qb, 0)
Xpass=up::<W>(fill::<W>(a[0] & !{ let f = if W { fill_s(b[0]) >> 8 } else { fill_n(b[0]) << 8 }; f + side1(f) }))|Ypass=step_d::<W>(if W { fill_s(b[0] & !{ let f = fill_n(a[0]) << 8; f + side1(f) }) } else { fill_n(b[0] & !{ let f = fill_s(a[0]) >> 8; f + side1(f) }) })
XnoPF=!fill_n(fill_s(a[0]))|YnoPF=!fill_n(fill_s(b[0]))|Xpush=side1(up::<W>(up::<W>(a[0]) & !occ))|Ypush=side1(step_d::<W>(step_d::<W>(b[0]) & !occ))|Xover=over(s, o, oa, a[5])|Yover=over(o, s, ob, b[5])'''.replace('\n', '|').split('|')
# two literals differ only in case (XP, Xp): own names for the men
ren = {'Xp': 'xpawns', 'Yp': 'ypawns'}
alltext = ' '.join(C)
used = {t.lstrip('!') for t in alltext.split()}
o = ''
for d in need:
    n, e = d.split('=', 1)
    if n in used: o += f'    let {ren.get(n, n.lower())} = {e.replace(" + ", " | ")};\n'
def fix(c):
    w = c.split(); return ex([('!' if x[0] == '!' else '') + ren.get(x.lstrip('!'), x.lstrip('!')) for x in w])
masks = [fix(c) for c in C]
while len(masks) % 4: masks.append('0')
for i, m in enumerate(masks): o += f'    out[{i}] = {m};\n'
o += '''    let near = |k: u64| step_k::<true>(step_k::<true>(k) | k) | k;
    let centre = A << 2 | A << 3 | A << 4 | A << 5; let zy = near(b[5]); let zx = near(a[5]) & !zy; let rest = !(zy | zx); let far = if W { !0u64 << 32 } else { !0u64 >> 32 };
    [zy, zx, rest & far & centre, rest & far & !centre, rest & !far & centre, rest & !far & !centre]
}
#[repr(align(32))] struct Al<T>(T);
static ROWS: Al<[i8; 512 * G]> = Al([1; 512 * G]);
/// Stops the compiler from knowing the result; returns something of it.
#[inline(never)] #[target_feature(enable = "avx2,bmi1,bmi2,popcnt")]
pub unsafe fn shadow(b: &BoardBB, att: &[u64; 64], black: bool) {
    use std::arch::x86_64::*;
    let (sw, sb) = (attacks::<true>(&b.pieces[0], att), attacks::<false>(&b.pieces[1], att));
    let mut m = Al([0u64; 4 * G]); let (x, y) = m.0.split_at_mut(2 * G);
    let (first, second) = if black { (y, x) } else { (x, y) };
    let rw = masks::<true>(&b.pieces[0], &b.pieces[1], b.occ[0], b.occ[1], &sw, &sb, first);
    let rb = masks::<false>(&b.pieces[1], &b.pieces[0], b.occ[1], b.occ[0], &sb, &sw, second);
    let mut c = Al([0u8; 32 * G]);
    unsafe {
        let low = _mm256_set1_epi8(15); let t = _mm256_broadcastsi128_si256(_mm_setr_epi8(0, 1, 1, 2, 1, 2, 2, 3, 1, 2, 2, 3, 2, 3, 3, 4));
        for g in 0..G {
            let r = if (g < G / 2) != black { &rw } else { &rb };
            let v = _mm256_load_si256(m.0.as_ptr().add(4 * g) as *const __m256i);
            // Counts of bits in bytes once, then kept by region: a region is a mask on bits, so it must come first.
            let n = |i: usize| { let v = _mm256_and_si256(v, _mm256_set1_epi64x(r[i] as i64)); let z = _mm256_add_epi8(_mm256_shuffle_epi8(t, _mm256_and_si256(v, low)), _mm256_shuffle_epi8(t, _mm256_and_si256(_mm256_srli_epi16::<4>(v), low))); _mm256_sad_epu8(z, _mm256_setzero_si256()) };
            let a = _mm256_or_si256(n(0), _mm256_slli_epi64::<8>(n(1))); let b = _mm256_or_si256(_mm256_slli_epi64::<16>(n(2)), _mm256_slli_epi64::<24>(n(3))); let d = _mm256_or_si256(_mm256_slli_epi64::<32>(n(4)), _mm256_slli_epi64::<40>(n(5)));
            _mm256_store_si256(c.0.as_mut_ptr().add(32 * g) as *mut __m256i, _mm256_or_si256(_mm256_or_si256(a, b), d));
        }
        let (mut s0, mut s1) = (_mm256_setzero_si256(), _mm256_setzero_si256()); let one = _mm256_set1_epi16(1);
        for i in 0..8 * G {
            let q = _mm256_set1_epi32((c.0.as_ptr() as *const i32).add(i).read()); let w = ROWS.0.as_ptr().add(64 * i) as *const __m256i;
            s0 = _mm256_add_epi32(s0, _mm256_madd_epi16(_mm256_maddubs_epi16(q, _mm256_load_si256(w)), one)); s1 = _mm256_add_epi32(s1, _mm256_madd_epi16(_mm256_maddubs_epi16(q, _mm256_load_si256(w.add(1))), one));
        }
        std::hint::black_box(_mm256_add_epi32(s0, s1));
    }
}
'''
open(R + '/src/dest.rs', 'a').write(o)
p = R + '/src/main.rs'; t = open(p).read()
if 'mod dest;' not in t: open(p, 'w').write(t.replace('mod rel;', 'mod rel;\nmod dest;', 1))
p = R + '/src/nnue.rs'; t = open(p).read()
if 'dest::ON' not in t:
    k = '        self.evaluate_with(stm, pieces, Some(rel.sums(self.top)))\n'; assert t.count(k) == 1
    open(p, 'w').write(t.replace(k, '        if crate::dest::ON { unsafe { crate::dest::shadow(&board.bb, rel.sets(self.top), stm as usize == 1) } }\n' + k))
p = R + '/src/rel.rs'; t = open(p).read()
if 'fn sets(' not in t:
    k = '    /// `movegen::threat_maps` for colour `by` of ply'; assert t.count(k) == 1
    open(p, 'w').write(t.replace(k, '    /// Attack sets of the pieces on ply `top`.\n    #[inline(always)]\n    pub(crate) fn sets(&self, top: usize) -> &[u64; 64] { &self.plies[top].last().att }\n\n' + k))
