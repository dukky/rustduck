//! Scored move lists of the move picker, and the vector kernels that fill
//! them and pick from them. Every kernel gives the lists, order included,
//! that the scalar loops give.

use crate::Move;

/// Most moves a picker list can hold: the generator's own limit. Illegal
/// positions can come close to it, legal ones have at most 218 moves.
pub(crate) const PICK_CAP: usize = 256;

/// Capacity of the scored lists: a whole vector may be stored at the end.
pub(crate) const SCORED_CAP: usize = PICK_CAP + 8;

/// A move and its ordering score in one word, the score on top.
#[derive(Copy, Clone, PartialEq, Eq)]
#[repr(transparent)]
pub(crate) struct Scored(i64);

impl Scored {
    #[inline(always)]
    pub(crate) fn new(mv: Move, score: i32) -> Self {
        Self((score as i64) << 32 | mv.raw() as i64)
    }

    #[inline(always)]
    pub(crate) fn mv(self) -> Move {
        // Bit 15 is set in every `Move`, and restoring it costs nothing here.
        Move::from_raw(self.0 as u16 | 0x8000)
    }

    #[cfg(test)]
    pub(crate) fn score(self) -> i32 {
        (self.0 >> 32) as i32
    }
}

/// Take out the first of the highest scored moves; the last move fills the gap.
#[inline]
pub(crate) fn take_best(list: &mut Vec<Scored>) -> Option<Move> {
    if list.is_empty() {
        return None;
    }
    let i = first_best(list);
    Some(list.swap_remove(i).mv())
}

/// Key of entry `i` (scalar form; the vector code builds the same number): the score above the inverted position, so the largest
/// key is the first of the best scores and one maximum finds it.
#[cfg(any(test, not(target_feature = "avx2")))]
#[inline(always)]
fn key(e: Scored, i: usize) -> i64 {
    (e.0 | 0xffff_ffff) - i as i64
}

/// Position of the first of the highest scores of a non-empty list.
#[cfg(not(target_feature = "avx2"))]
#[inline(always)]
fn first_best(list: &[Scored]) -> usize {
    first_best_scalar(list)
}

#[cfg(any(test, not(target_feature = "avx2")))]
#[inline(always)]
fn first_best_scalar(list: &[Scored]) -> usize {
    let best = list.iter().enumerate().fold(i64::MIN, |b, (i, &e)| b.max(key(e, i)));
    (u32::MAX - best as u32) as usize
}

/// As `first_best_scalar`, four entries at a time.
#[cfg(target_feature = "avx2")]
#[inline(always)]
fn first_best(list: &[Scored]) -> usize {
    use std::arch::x86_64::*;
    static LIVE: [i64; 8] = [-1, -1, -1, -1, 0, 0, 0, 0];
    let n = list.len();
    let p = list.as_ptr() as *const i64;
    // SAFETY: AVX2 is enabled for the whole build. `Scored` is an i64; whole
    // loads stay below `n`, and the masked load reads only its live entries.
    unsafe {
        let max = |a, b| _mm256_blendv_epi8(a, b, _mm256_cmpgt_epi64(b, a));
        let (mut best, mut pos) = (_mm256_set1_epi64x(i64::MIN), _mm256_set_epi64x(!3, !2, !1, !0));
        let mut i = 0;
        while i + 4 <= n {
            let v = _mm256_loadu_si256(p.add(i) as *const __m256i);
            best = max(best, _mm256_blend_epi32::<0x55>(v, pos));
            pos = _mm256_sub_epi64(pos, _mm256_set1_epi64x(4));
            i += 4;
        }
        if i < n {
            let live = _mm256_loadu_si256(LIVE.as_ptr().add(4 - (n - i)) as *const __m256i);
            let v = _mm256_blend_epi32::<0x55>(_mm256_maskload_epi64(p.add(i), live), pos);
            best = max(best, _mm256_blendv_epi8(_mm256_set1_epi64x(i64::MIN), v, live));
        }
        let (a, b) = (_mm256_castsi256_si128(best), _mm256_extracti128_si256::<1>(best));
        let m = _mm_blendv_epi8(a, b, _mm_cmpgt_epi64(b, a));
        let m = _mm_cvtsi128_si64(m).max(_mm_extract_epi64::<1>(m));
        (u32::MAX - m as u32) as usize
    }
}

/// The quiets of one stage with their scores, in two dense arrays. The word
/// of the entry at position `i` is its score above `255 - i`, so the largest
/// word is the first of the best scores and names its own position. Words past
/// the end are `DEAD`, up to a whole block, so the scan needs no tail case.
#[repr(align(64))]
pub(crate) struct QuietList {
    keys: [i32; QUIET_CAP],
    moves: [u16; QUIET_CAP],
    len: usize,
}

const BLOCK: usize = 16;
const QUIET_CAP: usize = PICK_CAP + BLOCK;
const DEAD: i32 = i32::MIN;
const POS_BITS: u32 = 8;
const _: () = assert!(PICK_CAP == 1 << POS_BITS);

/// Largest size of a quiet's score: what is left above the position. The
/// largest possible one is two histories (i16), a refutation bonus, the escape
/// bonus and a promotion, together below a quarter of this.
const QUIET_SCORE_MAX: i32 = (1 << (31 - POS_BITS)) - 1;

impl Default for QuietList {
    fn default() -> Self {
        Self { keys: [DEAD; QUIET_CAP], moves: [0; QUIET_CAP], len: 0 }
    }
}

impl QuietList {
    #[inline(always)]
    pub(crate) fn len(&self) -> usize {
        self.len
    }

    /// `DEAD` marks are only needed below `len`'s block, and the next scoring
    /// pass writes them, so emptying the list is one store.
    #[inline(always)]
    pub(crate) fn clear(&mut self) {
        self.len = 0;
    }

    /// Put an entry at position `i` without counting it (`set_len` does).
    #[inline(always)]
    pub(crate) fn put(&mut self, i: usize, mv: Move, score: i32) {
        debug_assert!(score.abs() <= QUIET_SCORE_MAX);
        self.keys[i] = score << POS_BITS | (PICK_CAP - 1 - i) as i32;
        self.moves[i] = mv.raw();
    }

    /// The first `n` entries, all written, are the list.
    #[inline(always)]
    pub(crate) fn set_len(&mut self, n: usize) {
        self.keys[n..n + BLOCK].fill(DEAD);
        self.len = n;
    }

    #[inline(always)]
    pub(crate) fn mv(&self, i: usize) -> Move {
        Move::from_raw(self.moves[i] | 0x8000)
    }

    #[inline(always)]
    pub(crate) fn score(&self, i: usize) -> i32 {
        self.keys[i] >> POS_BITS
    }

    /// The largest word of a non-empty list.
    #[cfg(not(target_feature = "avx2"))]
    #[inline(always)]
    fn largest(&self) -> i32 {
        let mut best = [DEAD; BLOCK];
        for block in self.keys.chunks_exact(BLOCK).take(self.len.div_ceil(BLOCK)) {
            for (b, &k) in best.iter_mut().zip(block) {
                *b = (*b).max(k);
            }
        }
        best.into_iter().fold(DEAD, i32::max)
    }

    #[cfg(target_feature = "avx2")]
    #[inline(always)]
    fn largest(&self) -> i32 {
        use std::arch::x86_64::*;
        // SAFETY: AVX2 is enabled for the whole build. `keys` is aligned to
        // 64 bytes, and the blocks holding `len <= PICK_CAP` entries are in it.
        unsafe {
            let p = self.keys.as_ptr() as *const __m256i;
            let (mut a, mut b) = (_mm256_load_si256(p), _mm256_load_si256(p.add(1)));
            let mut i = BLOCK;
            while i < self.len {
                a = _mm256_max_epi32(a, _mm256_load_si256(p.add(i / 8)));
                b = _mm256_max_epi32(b, _mm256_load_si256(p.add(i / 8 + 1)));
                i += BLOCK;
            }
            let m = _mm256_max_epi32(a, b);
            let m = _mm_max_epi32(_mm256_castsi256_si128(m), _mm256_extracti128_si256::<1>(m));
            let m = _mm_max_epi32(m, _mm_unpackhi_epi64(m, m));
            _mm_cvtsi128_si32(_mm_max_epi32(m, _mm_shuffle_epi32::<1>(m)))
        }
    }

    /// As `take_best` on a list of `Scored`.
    #[inline]
    pub(crate) fn take_best(&mut self) -> Option<Move> {
        if self.len == 0 {
            return None;
        }
        let i = PICK_CAP - 1 - (self.largest() as usize & (PICK_CAP - 1));
        let mv = self.mv(i);
        // The last entry fills the gap.
        self.len -= 1;
        let n = self.len;
        // SAFETY: `len` was at most `PICK_CAP` (`set_len` indexes past it).
        unsafe { std::hint::assert_unchecked(n < PICK_CAP) };
        self.keys[i] = self.keys[n] & -(PICK_CAP as i32) | (PICK_CAP - 1 - i) as i32;
        self.keys[n] = DEAD;
        self.moves[i] = self.moves[n];
        Some(mv)
    }
}

/// What the quiet kernel needs besides the moves (see `MovePicker::score_quiets`).
#[cfg(target_arch = "x86_64")]
pub(crate) struct QuietInputs<'a> {
    pub(crate) hist: &'a [[[[i16; 64]; 64]; 2]; 2],
    /// The continuation table and the previous move's row in it (never 0:
    /// that is a white pawn on a1).
    pub(crate) cont: Option<(&'a [[[i16; 64]; 6]; 768], usize)>,
    /// The mover's pieces by kind.
    pub(crate) pieces: &'a [u64; 6],
    pub(crate) threats: u64,
    pub(crate) threatened: u64,
    pub(crate) lesser: [u64; 8],
    pub(crate) escape: i32,
    /// First killer, counter move, second killer (0 = none), and what each adds.
    pub(crate) refutations: [(u16, i32); 3],
    /// Added per move kind (`Move` bits 12..15) and to every move.
    pub(crate) kind_bonus: [i32; 8],
}

#[cfg(target_arch = "x86_64")]
pub(crate) mod avx512 {
    use super::*;
    use std::arch::x86_64::*;

    /// Score `quiets` into `first` (refutations and moves with a positive
    /// history) and `second` (the rest), 16 at a time.
    ///
    /// # Safety
    /// The CPU must support avx512f and avx512bw. Every quiet's from-square
    /// must hold one of `pieces`.
    #[target_feature(enable = "avx512f,avx512bw")]
    pub(crate) unsafe fn score(q: &QuietInputs, quiets: &[Move], first: &mut QuietList, second: &mut QuietList) {
        assert!(quiets.len() <= PICK_CAP);
        let (one, sixty3) = (_mm512_set1_epi32(1), _mm512_set1_epi32(63));
        // Lanes whose square is in `set`; `high` marks squares 32 and up.
        let has = |set: u64, high: __mmask16, sq: __m512i| {
            let half = _mm512_mask_blend_epi32(high, _mm512_set1_epi32(set as i32), _mm512_set1_epi32((set >> 32) as i32));
            _mm512_test_epi32_mask(_mm512_rorv_epi32(half, sq), one)
        };
        let p = q.pieces;
        let l = &q.lesser;
        let lesser = _mm512_set_epi64(l[7] as i64, l[6] as i64, l[5] as i64, l[4] as i64, l[3] as i64, l[2] as i64, l[1] as i64, l[0] as i64);
        let b = &q.kind_bonus;
        let bonus = _mm512_set_epi32(0, 0, 0, 0, 0, 0, 0, 0, b[7], b[6], b[5], b[4], b[3], b[2], b[1], b[0]);
        let row = q.cont.map_or(1, |(_, row)| row);
        assert!((1..768).contains(&row));
        let lanes = _mm512_set_epi32(15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0);
        let row_start = _mm512_set1_epi32(row as i32 * 6 * 64);
        let (mut n_first, mut n_second) = (0, 0);
        for chunk in quiets.chunks(16) {
            let live = (u32::MAX >> (32 - chunk.len())) as __mmask16;
            // SAFETY: `Move` is a u16; the masked load reads `chunk` only.
            let m = _mm512_cvtepu16_epi32(_mm512_castsi512_si256(unsafe { _mm512_maskz_loadu_epi16(live as u32, chunk.as_ptr() as *const i16) }));
            let from = _mm512_and_si512(m, sixty3);
            let to = _mm512_and_si512(_mm512_srli_epi32::<6>(m), sixty3);
            let from_high = _mm512_test_epi32_mask(m, _mm512_set1_epi32(32));
            let to_high = _mm512_test_epi32_mask(m, _mm512_set1_epi32(32 << 6));
            // Mover kind from its three bit planes.
            let kind = _mm512_maskz_set1_epi32(has(p[1] | p[3] | p[5], from_high, from), 1);
            let kind = _mm512_mask_add_epi32(kind, has(p[2] | p[3], from_high, from), kind, _mm512_set1_epi32(2));
            let kind = _mm512_mask_add_epi32(kind, has(p[4] | p[5], from_high, from), kind, _mm512_set1_epi32(4));

            let hi = _mm512_or_si512(_mm512_slli_epi32::<6>(from), to);
            let hi = _mm512_mask_add_epi32(hi, has(q.threats, from_high, from), hi, _mm512_set1_epi32(1 << 13));
            let hi = _mm512_mask_add_epi32(hi, has(q.threats, to_high, to), hi, _mm512_set1_epi32(1 << 12));
            let zero = _mm512_setzero_si512();
            // The gathers read an i16 as the upper half of an i32 that starts
            // one entry earlier, so the shift extends its sign.
            // SAFETY: the indices are below 4 * 4096, the table's size, and
            // never 0 (a move from a1 to a1), so all reads are inside it.
            let h = unsafe { _mm512_mask_i32gather_epi32::<2>(zero, live, hi, (q.hist.as_ptr() as *const i16).wrapping_sub(1) as *const i32) };
            let h = _mm512_srai_epi32::<16>(h);
            let ch = match q.cont {
                Some((table, _)) => {
                    let ci = _mm512_add_epi32(_mm512_or_si512(_mm512_slli_epi32::<6>(kind), to), row_start);
                    // SAFETY: rows 1 to 767 (checked above) of 6 * 64 entries,
                    // so the indices are in 384..768 * 384.
                    let v = unsafe { _mm512_mask_i32gather_epi32::<2>(zero, live, ci, (table.as_ptr() as *const i16).wrapping_sub(1) as *const i32) };
                    _mm512_srai_epi32::<16>(v)
                }
                None => zero,
            };

            let mut score = _mm512_add_epi32(_mm512_add_epi32(h, ch), _mm512_permutexvar_epi32(_mm512_and_si512(_mm512_srli_epi32::<12>(m), _mm512_set1_epi32(7)), bonus));
            let mut refutation: __mmask16 = 0;
            for (mv, add) in q.refutations {
                let k = _mm512_cmpeq_epi32_mask(m, _mm512_set1_epi32(mv as i32)) & !refutation;
                score = _mm512_mask_add_epi32(score, k, score, _mm512_set1_epi32(add));
                refutation |= k;
            }
            // Word `2 * kind + to / 32` of `lesser` holds the square's bit.
            let word = _mm512_mask_add_epi32(_mm512_slli_epi32::<1>(kind), to_high, _mm512_slli_epi32::<1>(kind), one);
            let safe = _mm512_testn_epi32_mask(_mm512_rorv_epi32(_mm512_permutexvar_epi32(word, lesser), to), one);
            let esc = _mm512_maskz_set1_epi32(safe & has(q.threatened, from_high, from), q.escape);

            let priority = refutation | _mm512_cmpgt_epi32_mask(h, zero) | _mm512_cmpgt_epi32_mask(ch, zero);
            for (list, n, take, s) in [
                (&mut *first, &mut n_first, live & priority, score),
                (&mut *second, &mut n_second, live & !priority, _mm512_max_epi32(score, h)),
            ] {
                // Scores and positions as `QuietList::put` packs them.
                let k = _mm512_maskz_compress_epi32(take, _mm512_slli_epi32::<{ POS_BITS }>(_mm512_add_epi32(s, esc)));
                let k = _mm512_or_si512(k, _mm512_sub_epi32(_mm512_set1_epi32((PICK_CAP - 1 - *n) as i32), lanes));
                let v = _mm512_cvtepi32_epi16(_mm512_maskz_compress_epi32(take, m));
                // SAFETY: fewer than `quiets.len()` entries precede this store
                // of 16, and the arrays have 16 more than the most quiets.
                unsafe {
                    _mm512_storeu_si512(list.keys.as_mut_ptr().add(*n) as *mut __m512i, k);
                    _mm256_storeu_si256(list.moves.as_mut_ptr().add(*n) as *mut __m256i, v);
                }
                *n += take.count_ones() as usize;
            }
        }
        first.set_len(n_first);
        second.set_len(n_second);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Few distinct scores, so ties are common, and the extremes.
    #[test]
    fn take_best_takes_the_first_of_the_best() {
        let mut seed = 11u64;
        for n in 0..70usize {
            for round in 0..40 {
                let mut list: Vec<Scored> = (0..n)
                    .map(|i| {
                        let r = crate::tt::splitmix64(&mut seed);
                        let score = match round % 4 {
                            0 => (r % 3) as i32 - 1,
                            1 => r as i32,
                            2 => [i32::MIN, i32::MAX, 0][(r % 3) as usize],
                            _ => (r % 40_000) as i32 - 20_000,
                        };
                        Scored::new(Move::from_raw(0x8000 | i as u16), score)
                    })
                    .collect();
                let mut want: Vec<(u16, i32)> = list.iter().map(|e| (e.mv().raw(), e.score())).collect();
                loop {
                    // The plain scan: strictly greater wins.
                    let mut best = 0;
                    for i in 1..want.len() {
                        if want[i].1 > want[best].1 {
                            best = i;
                        }
                    }
                    if !want.is_empty() {
                        assert_eq!(first_best_scalar(&list), best);
                    }
                    let expected = (!want.is_empty()).then(|| want.swap_remove(best).0);
                    assert_eq!(take_best(&mut list).map(Move::raw), expected);
                    if expected.is_none() {
                        break;
                    }
                }
            }
        }
    }

    /// The packed list gives the moves of a plain scan, ties included.
    #[test]
    fn quiet_list_takes_the_first_of_the_best() {
        let mut seed = 5u64;
        let mut list = QuietList::default();
        for n in (0..70).chain(PICK_CAP - 3..=PICK_CAP) {
            for round in 0..40 {
                let mut want = Vec::new();
                for i in 0..n {
                    let r = crate::tt::splitmix64(&mut seed);
                    let score = match round % 3 {
                        0 => (r % 3) as i32 - 1,
                        1 => [-QUIET_SCORE_MAX, QUIET_SCORE_MAX, 0][(r % 3) as usize],
                        _ => (r % 200_000) as i32 - 100_000,
                    };
                    let mv = Move::from_raw(0x8000 | i as u16);
                    list.put(i, mv, score);
                    assert_eq!((list.mv(i), list.score(i)), (mv, score));
                    want.push((mv, score));
                }
                list.set_len(n);
                // Sometimes stop early, as a search does.
                for _ in 0..if round % 5 == 0 { n / 2 } else { n + 1 } {
                    let best = (0..want.len()).rev().max_by_key(|&i| want[i].1);
                    assert_eq!(list.take_best(), best.map(|i| want.swap_remove(i).0));
                }
            }
        }
    }
}
