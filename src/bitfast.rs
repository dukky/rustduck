//! Research only (bet-bitboards-1231): the machine's side of a written-out circuit. A gate gives 64 answers; adding its weight to the scores of
//! all 64 squares is one masked byte addition on AVX-512, two short sequences on AVX2.
use super::*;
use crate::bitboard::*;
const A: u64 = 0x0101_0101_0101_0101;
const H: u64 = A << 7;
#[inline(always)] fn up(mut b: u64) -> u64 { b |= b << 8; b |= b << 16; b | b << 32 }
#[inline(always)] fn down(mut b: u64) -> u64 { b |= b >> 8; b |= b >> 16; b | b >> 32 }
#[inline(always)] fn pu(p: u64) -> u64 { (p & !A) << 7 | (p & !H) << 9 }
#[inline(always)] fn pd(p: u64) -> u64 { (p & !A) >> 9 | (p & !H) >> 7 }
#[inline(always)] fn spread(r: u64) -> u64 { let h = r | (r & !A) >> 1 | (r & !H) << 1; h | h << 8 | h >> 8 }
#[inline(always)] fn each(mut b: u64, f: impl Fn(usize) -> u64) -> u64 { let mut m = 0; while b != 0 { m |= f(b.trailing_zeros() as usize); b &= b - 1 } m }
#[inline(always)] fn side(p: &[u64; 6], occ: u64, upw: bool) -> [u64; 6] {
    let (l, r) = if upw { ((p[0] & !A) << 7, (p[0] & !H) << 9) } else { ((p[0] & !A) >> 9, (p[0] & !H) >> 7) };
    let (mut all, mut two) = (l | r, l & r); let mut fam = [0u64; 4];
    for k in 1..5 { let mut b = p[k]; while b != 0 { let s = b.trailing_zeros() as usize; b &= b - 1; let m = match k { 1 => knight_attacks(s), 2 => bishop_attacks(s, occ), 3 => rook_attacks(s, occ), _ => bishop_attacks(s, occ) | rook_attacks(s, occ) }; two |= all & m; all |= m; fam[k - 1] |= m } }
    let k = king_attacks(p[5].trailing_zeros() as usize & 63); two |= all & k; all |= k;
    [fam[0], fam[1], fam[2], fam[3], all, two]
}
fn hits(b: &[u64; 6], last: u64, occ: u64) -> u64 {
    if last == 0 { return 0 } let s = last.trailing_zeros() as usize;
    if b[0] & last != 0 { pd(last) } else if b[1] & last != 0 { knight_attacks(s) } else if b[2] & last != 0 { bishop_attacks(s, occ) } else if b[3] & last != 0 { rook_attacks(s, occ) } else if b[4] & last != 0 { bishop_attacks(s, occ) | rook_attacks(s, occ) } else if b[5] & last != 0 { king_attacks(s) } else { 0 }
}
/// Men of `own` alone between `t` and a line piece.
fn between(t: usize, own: u64, occ: u64, diag: u64, orth: u64) -> u64 {
    let mut m = 0; let (b, r) = (bishop_attacks(t, occ), rook_attacks(t, occ));
    let mut x = bishop_attacks(t, occ & !(b & own)) & !b & diag; while x != 0 { let s = x.trailing_zeros() as usize; x &= x - 1; m |= bishop_attacks(s, occ) & b & own }
    let mut x = rook_attacks(t, occ & !(r & own)) & !r & orth; while x != 0 { let s = x.trailing_zeros() as usize; x &= x - 1; m |= rook_attacks(s, occ) & r & own }
    m
}
/// Scores by square: 0 to 5 = target square for each kind of mover, 6 = target square for all, 7 = square of origin.
#[repr(align(64))]
pub(super) struct Tables { pub(super) v: [[i8; 64]; 8] }
impl Tables {
    pub(super) fn new() -> Self { Tables { v: [[0; 64]; 8] } }
    #[inline(always)]
    fn add(&mut self, t: usize, w: i8, m: u64) {
        #[cfg(all(target_arch = "x86_64", target_feature = "avx512bw"))]
        // SAFETY: the feature is there at compile time; the table is 64 aligned bytes.
        unsafe { use std::arch::x86_64::*; let p = self.v[t].as_mut_ptr() as *mut __m512i; let v = _mm512_load_si512(p as _); _mm512_store_si512(p as _, _mm512_mask_adds_epi8(v, m, v, _mm512_set1_epi8(w))); }
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2", not(target_feature = "avx512bw")))]
        // SAFETY: as above, two halves of 32 bytes.
        unsafe { use std::arch::x86_64::*; let bit = _mm256_set1_epi64x(0x8040_2010_0804_0201u64 as i64);
            let sh = _mm256_setr_epi8(0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3);
            for h in 0..2 { let p = self.v[t].as_mut_ptr().add(32 * h) as *mut __m256i; let x = _mm256_and_si256(_mm256_shuffle_epi8(_mm256_set1_epi32((m >> (32 * h)) as i32), sh), bit); let on = _mm256_cmpeq_epi8(x, bit); _mm256_store_si256(p, _mm256_adds_epi8(_mm256_load_si256(p), _mm256_and_si256(on, _mm256_set1_epi8(w)))) } }
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        for s in 0..64 { if m >> s & 1 == 1 { self.v[t][s] = self.v[t][s].saturating_add(w) } }
    }
    #[inline(always)]
    pub(super) fn score(&self, kind: usize, from: usize, to: usize) -> i32 { self.v[kind][to] as i32 + self.v[6][to] as i32 + self.v[7][from] as i32 }
}
#[path = "bitgen.rs"]
mod gen;
pub(super) fn tables(board: &Board, prev: Option<Move>) -> Tables { let mut t = Tables::new(); gen::fill(&board.bb.pieces, color_index(board.side_to_move), prev, &mut t); t }
pub(super) use gen::{BASE, UNIT};

impl MovePicker {
    pub(super) fn score_quiets_fast(&mut self, board: &Board, engine: &EngineState) {
        let t = tables(board, self.prev_move);
        const K: f32 = 13_000.0; let q = |x: f32| (x * K) as i32;
        let (wh, wc) = ((BASE[0] * K / 16384.0 * 1024.0) as i32, (BASE[1] * K / 16384.0 * 1024.0) as i32); let unit = (K / UNIT) as i32;
        let side = board.side_to_move; let x = if side == Color::Black { 56 } else { 0 };
        let escape = engine.search_params.threat_escape_bonus; let row = cont_row(board, self.prev_move); let cont = row.map_or(&crate::picklist::NO_ROW, |r| &engine.continuation_history[r]);
        let b = &mut **self.bufs; let hist = &engine.history[color_index(side)]; let mut n = 0;
        for mv in b.unscored_quiets.drain(..) {
            let (from, to, kind) = (mv.from() as usize, mv.to() as usize, mover_kind(board, mv)); let (tf, tt) = threat_slot(self.threats, mv);
            let (h, ch) = (hist[tf][tt][from][to] as i32, cont[kind][to] as i32); let m = Some(mv);
            let mut s = (h * wh + ch * wc >> 10) + ((h > 0) | (ch > 0)) as i32 * q(BASE[2]) + t.score(kind, from ^ x, to ^ x) * unit;
            if m == self.killers[0] { s += q(BASE[5]) } else if m == self.counter_move { s += q(BASE[4]) } else if m == self.killers[1] { s += q(BASE[3]) }
            if self.threatened >> from & 1 != 0 && threat_escape_bonus(board, &self.maps, self.threatened, mv, escape) != 0 { s += q(BASE[6]) }
            b.priority_quiets.put(n, mv, s); n += 1;
        }
        b.priority_quiets.set_len(n); b.quiets.set_len(0);
    }
}

/// Largest and mean difference to the interpreter, printed now and then.
pub(super) fn check(d: f32) {
    thread_local! { static S: std::cell::Cell<(u64, f64, f32)> = const { std::cell::Cell::new((0, 0.0, 0.0)) }; }
    let (n, s, m) = S.get(); S.set((n + 1, s + d as f64, m.max(d)));
    if (n + 1).is_power_of_two() && n > 4000 { println!("info string {} moves, mean difference {:.4}, largest {:.3}", n + 1, (s + d as f64) / (n + 1) as f64, m.max(d)) }
}

/// `bitbench FILE`: nanoseconds for the 32 gates with everything they read, positions one after another; then each waiting for the one before.
pub(crate) fn bench(path: &str) {
    let mut b = Board::new();
    let p: Vec<[[u64; 6]; 2]> = std::fs::read_to_string(path.trim()).unwrap().lines().map(|l| { b.set_fen(l); b.bb.pieces }).collect();
    let n = p.len();
    for (name, wait) in [("one after another", false), ("each waiting for the last", true)] {
        let mut best = f64::MAX;
        for _ in 0..40 {
            let t0 = std::time::Instant::now(); let mut x = 0usize;
            for r in 0..50 * n { let mut t = Tables::new(); let i = (r + if wait { x & 1 } else { 0 }) % n; gen::fill(&p[i], r & 1, None, &mut t); x = x.wrapping_add(std::hint::black_box(&t).v[6][r & 63] as usize); }
            std::hint::black_box(x); best = best.min(t0.elapsed().as_nanos() as f64 / (50 * n) as f64);
        }
        println!("{name}: {best:.1} ns");
    }
}
