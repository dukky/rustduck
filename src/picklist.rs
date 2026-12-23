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
    /// As words too, so that one shuffle orders both arrays.
    moves: [u32; QUIET_CAP],
    len: usize,
    /// The largest word if `peek` has found it since the last change, or `DEAD`.
    ahead: i32,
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
        Self { keys: [DEAD; QUIET_CAP], moves: [0; QUIET_CAP], len: 0, ahead: DEAD }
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
        self.ahead = DEAD;
    }

    /// Put an entry at position `i` without counting it (`set_len` does).
    #[inline(always)]
    pub(crate) fn put(&mut self, i: usize, mv: Move, score: i32) {
        debug_assert!(score.abs() <= QUIET_SCORE_MAX);
        self.keys[i] = score << POS_BITS | (PICK_CAP - 1 - i) as i32;
        self.moves[i] = mv.raw() as u32;
    }

    /// The first `n` entries, all written, are the list.
    #[inline(always)]
    pub(crate) fn set_len(&mut self, n: usize) {
        self.keys[n..n + BLOCK].fill(DEAD);
        self.len = n;
        self.ahead = DEAD;
    }

    #[inline(always)]
    pub(crate) fn mv(&self, i: usize) -> Move {
        Move::from_raw(self.moves[i] as u16 | 0x8000)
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

    /// The move `take_best` gives next if the list stays as it is. The scan
    /// is not wasted: `take_best` then starts from its result.
    #[inline]
    pub(crate) fn peek(&mut self) -> Option<Move> {
        if self.len == 0 {
            return None;
        }
        self.ahead = self.largest();
        Some(self.mv(PICK_CAP - 1 - (self.ahead as usize & (PICK_CAP - 1))))
    }

    /// As `take_best` on a list of `Scored`.
    #[inline]
    pub(crate) fn take_best(&mut self) -> Option<Move> {
        if self.len == 0 {
            return None;
        }
        let best = if self.ahead == DEAD { self.largest() } else { self.ahead };
        self.ahead = DEAD;
        let i = PICK_CAP - 1 - (best as usize & (PICK_CAP - 1));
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
    /// Likewise for the follow-up table (None too when that history is off).
    pub(crate) followup: Option<(&'a [[[i16; 64]; 6]; 768], usize)>,
    /// Likewise at four plies.
    pub(crate) ply4: Option<(&'a [[[i16; 64]; 6]; 768], usize)>,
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

/// How the quiets are scored. Every kernel gives the same lists.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub(crate) enum Kernel {
    Scalar,
    #[cfg(target_feature = "avx2")]
    Avx2,
    #[cfg(target_arch = "x86_64")]
    Avx512,
}

impl Kernel {
    /// The fastest one here.
    #[inline(always)]
    pub(crate) fn best() -> Self {
        #[cfg(target_arch = "x86_64")]
        if crate::emit::vector_lists() {
            return Kernel::Avx512;
        }
        #[cfg(target_feature = "avx2")]
        return Kernel::Avx2;
        #[cfg(not(target_feature = "avx2"))]
        Kernel::Scalar
    }

    /// Every one that runs here.
    #[cfg(test)]
    pub(crate) fn all() -> Vec<Self> {
        let mut all = vec![Kernel::Scalar];
        #[cfg(target_feature = "avx2")]
        all.push(Kernel::Avx2);
        #[cfg(target_arch = "x86_64")]
        if crate::emit::vector_lists() {
            all.push(Kernel::Avx512);
        }
        all
    }
}

#[cfg(target_feature = "avx2")]
pub(crate) mod avx2 {
    use super::*;
    use std::arch::x86_64::*;

    #[repr(align(32))]
    struct Aligned<T>(T);

    /// For each mask of eight lanes the numbers of its lanes, in order: the
    /// shuffle that moves them to the front.
    static FRONT: [u64; 256] = {
        let mut t = [0u64; 256];
        let mut mask = 0;
        while mask < 256 {
            let (mut lane, mut n) = (0, 0);
            while lane < 8 {
                if mask >> lane & 1 != 0 {
                    t[mask] |= lane << (8 * n);
                    n += 1;
                }
                lane += 1;
            }
            mask += 1;
        }
        t
    };

    /// As `avx512::score`: 16 quiets at a time, the two histories read one
    /// entry after the other (gathers are slow on many of these CPUs).
    pub(crate) fn score(q: &QuietInputs, quiets: &Vec<Move>, first: &mut QuietList, second: &mut QuietList) {
        let len = quiets.len();
        assert!(len <= PICK_CAP && quiets.capacity() >= len + 16);
        let p = q.pieces;
        let row = q.cont.map_or(NO_ROW.as_ptr(), |(table, row)| table[row].as_ptr()) as *const i16;
        let followup_row = q.followup.map_or(NO_ROW.as_ptr(), |(table, row)| table[row].as_ptr()) as *const i16;
        let weight = crate::tunables::followup_weight_64();
        let ply4_row = q.ply4.map_or(NO_ROW.as_ptr(), |(table, row)| table[row].as_ptr()) as *const i16;
        let ply4_weight = crate::tunables::ply4_weight_64();
        let sum_order = weight != 0;
        let hist = q.hist.as_ptr() as *const i16;
        let plain = q.kind_bonus[0];
        // SAFETY: AVX2 is enabled for the whole build. The moves are loaded
        // from inside the vector's allocation. Whatever a lane past the end
        // holds, its squares are below 64 and its piece kind below 6 (`pieces`
        // are disjoint), so the history indices are below 4 * 4096 and 6 * 64,
        // the sizes of the two tables. Fewer than `len` entries precede a
        // store of eight, and the lists have 16 more than the most quiets.
        unsafe {
            let bytes = |set: u64| _mm256_set1_epi64x(set as i64);
            let has = |set: __m256i, (byte, bit): (__m256i, __m256i)| _mm256_cmpeq_epi16(_mm256_and_si256(_mm256_shuffle_epi8(set, byte), bit), bit);
            let word = |v: i16| _mm256_set1_epi16(v);
            let bits = bytes(0x8040_2010_0804_0201);
            // The byte of a set that holds a square, and its bit there. Bit 7
            // of an index makes the upper byte of the lane 0.
            let square = |sq: __m256i| {
                let top = word(0x8000u16 as i16);
                (_mm256_or_si256(_mm256_srli_epi16::<3>(sq), top), _mm256_shuffle_epi8(bits, _mm256_or_si256(_mm256_and_si256(sq, word(7)), top)))
            };
            let (odd, two, four) = (bytes(p[1] | p[3] | p[5]), bytes(p[2] | p[3]), bytes(p[4] | p[5]));
            let (threats, threatened) = (bytes(q.threats), bytes(q.threatened));
            let (by_pawn, by_minor, by_rook) = (bytes(q.lesser[1]), bytes(q.lesser[3]), bytes(q.lesser[4]));
            let refutations = q.refutations.map(|(mv, _)| word(mv as i16));
            let zero = _mm256_setzero_si256();
            let lanes = _mm256_set_epi32(7, 6, 5, 4, 3, 2, 1, 0);
            let (mut n_first, mut n_second) = (0, 0);
            let mut base = 0;
            while base < len {
                let m = _mm256_loadu_si256(quiets.as_ptr().add(base) as *const __m256i);
                let from = _mm256_and_si256(m, word(63));
                let to = _mm256_and_si256(_mm256_srli_epi16::<6>(m), word(63));
                let (f, t) = (square(from), square(to));
                let kind = _mm256_or_si256(
                    _mm256_or_si256(_mm256_and_si256(has(odd, f), word(1)), _mm256_and_si256(has(two, f), word(2))),
                    _mm256_and_si256(has(four, f), word(4)),
                );
                let attacked = _mm256_or_si256(_mm256_and_si256(has(threats, f), word(1 << 13)), _mm256_and_si256(has(threats, t), word(1 << 12)));
                let hi = _mm256_or_si256(_mm256_or_si256(_mm256_slli_epi16::<6>(from), to), attacked);
                let ci = _mm256_or_si256(_mm256_slli_epi16::<6>(kind), to);
                let (mut his, mut cis) = (Aligned([0u16; 16]), Aligned([0u16; 16]));
                _mm256_store_si256(his.0.as_mut_ptr() as *mut __m256i, hi);
                _mm256_store_si256(cis.0.as_mut_ptr() as *mut __m256i, ci);
                let read = |table: *const i16, at: &[u16; 16]| {
                    let e = |i: usize| *table.add(at[i] as usize);
                    let low = _mm_set_epi16(e(7), e(6), e(5), e(4), e(3), e(2), e(1), e(0));
                    _mm256_set_m128i(_mm_set_epi16(e(15), e(14), e(13), e(12), e(11), e(10), e(9), e(8)), low)
                };
                let (h, ch) = (read(hist, &his.0), read(row, &cis.0));
                let fu = if sum_order && q.followup.is_some() { read(followup_row, &cis.0) } else { zero };
                let p4 = if sum_order && ply4_weight != 0 && q.ply4.is_some() { read(ply4_row, &cis.0) } else { zero };

                let refutation = _mm256_or_si256(
                    _mm256_or_si256(_mm256_cmpeq_epi16(m, refutations[0]), _mm256_cmpeq_epi16(m, refutations[1])),
                    _mm256_cmpeq_epi16(m, refutations[2]),
                );
                let priority = _mm256_or_si256(refutation, _mm256_or_si256(_mm256_cmpgt_epi16(h, zero), _mm256_cmpgt_epi16(ch, zero)));
                // Only knights, bishops, rooks and queens are `threatened`.
                let (rook, queen) = (_mm256_cmpeq_epi16(kind, word(3)), _mm256_cmpeq_epi16(kind, word(4)));
                let still = _mm256_blendv_epi8(_mm256_blendv_epi8(has(by_pawn, t), has(by_minor, t), rook), has(by_rook, t), queen);
                let escapes = _mm256_andnot_si256(still, has(threatened, f));

                let count = (len - base).min(16);
                let mut add = [zero; 2];
                let ordinary = _mm256_andnot_si256(refutation, _mm256_cmpeq_epi16(_mm256_and_si256(m, word(0x7000)), zero));
                let mut special = !(_mm256_movemask_epi8(ordinary) as u32) as u64 & ((1 << (2 * count)) - 1) & 0x5555_5555;
                if special != 0 {
                    crate::cold_path();
                    let mut extra = Aligned([0i32; 16]);
                    while special != 0 {
                        let i = special.trailing_zeros() as usize / 2;
                        special &= special - 1;
                        let mv = quiets[base + i].raw();
                        extra.0[i] = q.kind_bonus[(mv >> 12 & 7) as usize] - plain
                            + q.refutations.iter().find(|r| r.0 == mv).map_or(0, |r| r.1);
                    }
                    let e = extra.0.as_ptr() as *const __m256i;
                    add = [_mm256_load_si256(e), _mm256_load_si256(e.add(1))];
                }

                for (half, add) in add.into_iter().enumerate() {
                    if half * 8 >= count {
                        break;
                    }
                    let part = |v: __m256i| if half == 0 { _mm256_castsi256_si128(v) } else { _mm256_extracti128_si256::<1>(v) };
                    let wide = |v: __m256i| _mm256_cvtepi16_epi32(part(v));
                    let h = wide(h);
                    let s = _mm256_add_epi32(_mm256_add_epi32(h, wide(ch)), _mm256_add_epi32(add, _mm256_set1_epi32(plain)));
                    let escape = _mm256_and_si256(wide(escapes), _mm256_set1_epi32(q.escape));
                    let (s, priority) = if sum_order {
                        let weigh = |v, w| _mm256_srai_epi32::<6>(_mm256_mullo_epi32(wide(v), _mm256_set1_epi32(w)));
                        let s = _mm256_add_epi32(s, _mm256_add_epi32(weigh(fu, weight), weigh(p4, ply4_weight)));
                        let s = _mm256_add_epi32(s, escape);
                        (s, _mm256_or_si256(wide(refutation), _mm256_cmpgt_epi32(s, zero)))
                    } else {
                        let priority = wide(priority);
                        (_mm256_add_epi32(_mm256_blendv_epi8(_mm256_max_epi32(s, h), s, priority), escape), priority)
                    };
                    let (k, m) = (_mm256_slli_epi32::<{ POS_BITS as i32 }>(s), _mm256_cvtepu16_epi32(part(m)));
                    let live = if count - half * 8 >= 8 { 0xff } else { (1usize << (count - half * 8)) - 1 };
                    let take = _mm256_movemask_ps(_mm256_castsi256_ps(priority)) as usize;
                    for (list, n, take) in [(&mut *first, &mut n_first, take & live), (&mut *second, &mut n_second, !take & live)] {
                        let front = _mm256_cvtepu8_epi32(_mm_loadl_epi64(&FRONT[take] as *const u64 as *const __m128i));
                        let at = _mm256_sub_epi32(_mm256_set1_epi32((PICK_CAP - 1 - *n) as i32), lanes);
                        let k = _mm256_or_si256(_mm256_permutevar8x32_epi32(k, front), at);
                        _mm256_storeu_si256(list.keys.as_mut_ptr().add(*n) as *mut __m256i, k);
                        _mm256_storeu_si256(list.moves.as_mut_ptr().add(*n) as *mut __m256i, _mm256_permutevar8x32_epi32(m, front));
                        *n += take.count_ones() as usize;
                    }
                }
                base += 16;
            }
            first.set_len(n_first);
            second.set_len(n_second);
        }
    }
}

/// The continuation history when there is no previous move.
pub(crate) static NO_ROW: [[i16; 64]; 6] = [[0; 64]; 6];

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
        let weight = crate::tunables::followup_weight_64();
        let sum_order = weight != 0;
        assert!([q.followup, q.ply4].iter().flatten().all(|&(_, row)| (1..768).contains(&row)));
        // The first table counts with the follow-up weight, the second with its own.
        let two = [(q.followup, weight), (q.ply4, crate::tunables::ply4_weight_64())];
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

            if sum_order {
                for (table, weight) in two {
                    let (Some((table, row)), true) = (table, weight != 0) else { continue };
                    let fi = _mm512_add_epi32(_mm512_or_si512(_mm512_slli_epi32::<6>(kind), to), _mm512_set1_epi32(row as i32 * 6 * 64));
                    // SAFETY: as for the continuation table, rows checked above.
                    let v = unsafe { _mm512_mask_i32gather_epi32::<2>(zero, live, fi, (table.as_ptr() as *const i16).wrapping_sub(1) as *const i32) };
                    let fu = _mm512_mullo_epi32(_mm512_srai_epi32::<16>(v), _mm512_set1_epi32(weight));
                    score = _mm512_add_epi32(score, _mm512_srai_epi32::<6>(fu));
                }
            }
            let priority = if sum_order {
                refutation | _mm512_cmpgt_epi32_mask(_mm512_add_epi32(score, esc), zero)
            } else {
                refutation | _mm512_cmpgt_epi32_mask(h, zero) | _mm512_cmpgt_epi32_mask(ch, zero)
            };
            for (list, n, take, s) in [
                (&mut *first, &mut n_first, live & priority, score),
                (&mut *second, &mut n_second, live & !priority, if sum_order { score } else { _mm512_max_epi32(score, h) }),
            ] {
                // Scores and positions as `QuietList::put` packs them.
                let k = _mm512_maskz_compress_epi32(take, _mm512_slli_epi32::<{ POS_BITS }>(_mm512_add_epi32(s, esc)));
                let k = _mm512_or_si512(k, _mm512_sub_epi32(_mm512_set1_epi32((PICK_CAP - 1 - *n) as i32), lanes));
                let v = _mm512_maskz_compress_epi32(take, m);
                // SAFETY: fewer than `quiets.len()` entries precede this store
                // of 16, and the arrays have 16 more than the most quiets.
                unsafe {
                    _mm512_storeu_si512(list.keys.as_mut_ptr().add(*n) as *mut __m512i, k);
                    _mm512_storeu_si512(list.moves.as_mut_ptr().add(*n) as *mut __m512i, v);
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
                    if crate::tt::splitmix64(&mut seed) % 2 == 0 {
                        assert_eq!(list.peek(), best.map(|i| want[i].0));
                    }
                    assert_eq!(list.take_best(), best.map(|i| want.swap_remove(i).0));
                }
            }
        }
    }
}
