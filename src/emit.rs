//! Vector kernels that write one packed move per set bit of a target
//! bitboard. Each kernel writes the move `base + (sq << 6) + (with_sq ? sq : 0)`
//! (16-bit wrapping arithmetic) for every square `sq` of `targets`, in
//! ascending square order, exactly as the scalar loop in `movegen` does.
//! `base` carries the high marker bit, the move kind and either the origin
//! square (`with_sq = false`) or minus the square offset of the move
//! (`with_sq = true`, origin = `sq - delta`).
//!
//! Kernels may write past the moves they produce: callers guarantee
//! `MAX_EMIT_SLACK` writable `u16` slots beyond the last move.

use crate::Move;

/// Extra `u16` slots a kernel may write past its last move.
pub(crate) const MAX_EMIT_SLACK: usize = 32;

/// `sq << 6` per square, the destination field of a packed move.
#[allow(dead_code)]
static TO_FIELD: [u16; 64] = {
    let mut t = [0u16; 64];
    let mut i = 0;
    while i < 64 {
        t[i] = (i as u16) << 6;
        i += 1;
    }
    t
};

/// The square index per square.
#[allow(dead_code)]
static SQ_FIELD: [u16; 64] = {
    let mut t = [0u16; 64];
    let mut i = 0;
    while i < 64 {
        t[i] = i as u16;
        i += 1;
    }
    t
};

/// Scalar reference: the loop the vector kernels replace.
///
/// # Safety
/// `dst` must be valid for writes of `targets.count_ones() + 4` `u16`s.
#[inline(always)]
pub(crate) unsafe fn write_scalar(dst: *mut u16, mut targets: u64, base: u16, with_sq: bool) -> usize {
    let mut n = 0;
    // With a cheap `trailing_zeros` four at a time, even for an empty set: most
    // are smaller, and how much smaller is hard to predict. Slots past the last move get
    // scratch values.
    #[cfg(target_feature = "bmi1")]
    {
        let count = targets.count_ones() as usize;
        loop {
            for i in 0..4 {
                let sq = targets.trailing_zeros() as u16;
                targets &= targets.wrapping_sub(1);
                let v = base.wrapping_add(sq << 6).wrapping_add(if with_sq { sq } else { 0 });
                // SAFETY: at most four slots past the last move, within the
                // caller's guarantee.
                unsafe { dst.add(n + i).write(v) };
            }
            n += 4;
            if targets == 0 {
                return count;
            }
        }
    }
    #[cfg(not(target_feature = "bmi1"))]
    while targets != 0 {
        let sq = targets.trailing_zeros() as u16;
        targets &= targets - 1;
        let v = base.wrapping_add(sq << 6).wrapping_add(if with_sq { sq } else { 0 });
        // SAFETY: n < count_ones(targets), within the caller's guarantee.
        unsafe { dst.add(n).write(v) };
        n += 1;
    }
    #[cfg(not(target_feature = "bmi1"))]
    n
}

/// Whether the picker's lists are built with the AVX-512 kernels here.
#[inline(always)]
pub(crate) fn vector_lists() -> bool {
    #[cfg(target_arch = "x86_64")]
    return avx512::available();
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// Move the ordinary quiets of `moves` to `quiets` (cleared first) and keep
/// the tactical moves (captures by `them`, the opponent's pieces, en passant
/// and queen promotions), both in order. `skip` goes to neither list; returns
/// whether it was found.
#[inline]
pub(crate) fn split_tactical(moves: &mut Vec<Move>, quiets: &mut Vec<Move>, them: u64, skip: Option<Move>) -> bool {
    moves.reserve(MAX_EMIT_SLACK);
    quiets.clear();
    quiets.reserve(moves.len() + MAX_EMIT_SLACK);
    let skip = skip.map_or(0, Move::raw);
    let n = moves.len();
    let (src, dst) = (moves.as_mut_ptr() as *mut u16, quiets.as_mut_ptr() as *mut u16);
    // SAFETY: `Move` is `repr(transparent)` over a u16; `src` holds `n` moves
    // and, like `dst`, has room for `n + MAX_EMIT_SLACK`. Below the counts
    // they return (together at most `n`) both kernels leave moves read from
    // `src`; the AVX-512 one runs only where the CPU has its features.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        let (tactical, quiet) = if avx512::available() {
            avx512::split(src, dst, n, them, skip)
        } else {
            #[cfg(target_feature = "avx2")]
            let lists = split_avx2(src, dst, n, them, skip);
            #[cfg(not(target_feature = "avx2"))]
            let lists = split_scalar(src, dst, n, them, skip);
            lists
        };
        #[cfg(not(target_arch = "x86_64"))]
        let (tactical, quiet) = split_scalar(src, dst, n, them, skip);
        moves.set_len(tactical);
        quiets.set_len(quiet);
        tactical + quiet < n
    }
}

/// The kernel of `split_tactical`, without a branch per move: every move is
/// written to both lists and only the right length grows.
///
/// # Safety
/// `src` must hold `n` moves and `dst` have room for `n`.
#[inline]
unsafe fn split_scalar(src: *mut u16, dst: *mut u16, n: usize, them: u64, skip: u16) -> (usize, usize) {
    let (mut tactical, mut quiet) = (0, 0);
    for i in 0..n {
        // SAFETY: both counts are at most `i < n`.
        unsafe {
            let m = *src.add(i);
            let kind = (m >> 12) & 7;
            let t = ((them >> ((m >> 6) & 63)) & 1 != 0) | (kind == 4) | (kind == 5);
            let keep = m != skip;
            *src.add(tactical) = m;
            *dst.add(quiet) = m;
            tactical += (t & keep) as usize;
            quiet += (!t & keep) as usize;
        }
    }
    (tactical, quiet)
}

/// `split_scalar`, 16 moves at a time. Few moves are tactical, so the quiets
/// between them are copied in runs, one store each.
///
/// # Safety
/// `src` must hold `n` moves with 16 more slots allocated, and `dst` have
/// room for `n + 16`.
#[cfg(target_feature = "avx2")]
#[inline]
unsafe fn split_avx2(src: *mut u16, dst: *mut u16, n: usize, them: u64, skip: u16) -> (usize, usize) {
    use std::arch::x86_64::*;
    // SAFETY: AVX2 is enabled for the whole build. Loads read at most 16
    // slots from a move of the list, stores write 16 from a count of at most
    // the moves already read, all inside the slack stated above. The writes to
    // `src` go to slots of moves already read.
    unsafe {
        let them = _mm256_set1_epi64x(them as i64);
        let bits = _mm256_set1_epi64x(0x8040_2010_0804_0201u64 as i64);
        // Shuffle indices with bit 7 set in the upper byte, which reads as 0.
        let (seven, zero_top) = (_mm256_set1_epi16(7), _mm256_set1_epi16(0x8000u16 as i16));
        let (kinds, special) = (_mm256_set1_epi16(0x6000), _mm256_set1_epi16(0x4000));
        let skip = _mm256_set1_epi16(skip as i16);
        let (mut tactical, mut quiet, mut base) = (0, 0, 0);
        while base < n {
            let m = _mm256_loadu_si256(src.add(base) as *const __m256i);
            // Byte `to / 8` of `them`, and bit `to % 8`.
            let byte = _mm256_shuffle_epi8(them, _mm256_or_si256(_mm256_and_si256(_mm256_srli_epi16::<9>(m), seven), zero_top));
            let bit = _mm256_shuffle_epi8(bits, _mm256_or_si256(_mm256_and_si256(_mm256_srli_epi16::<6>(m), seven), zero_top));
            let capture = _mm256_cmpeq_epi16(_mm256_and_si256(byte, bit), bit);
            // Kinds 4 and 5: queen promotion, en passant.
            let t = _mm256_or_si256(capture, _mm256_cmpeq_epi16(_mm256_and_si256(m, kinds), special));
            let gone = _mm256_cmpeq_epi16(m, skip);
            let count = (n - base).min(16);
            // Two mask bits per move.
            let live = (u32::MAX as u64 >> (32 - 2 * count)) as u32;
            let gone = _mm256_movemask_epi8(gone) as u32 & live;
            let t = _mm256_movemask_epi8(t) as u32 & live & !gone;
            let (mut stops, mut start) = ((t | gone) & 0x5555_5555, 0);
            while stops != 0 {
                let i = stops.trailing_zeros() as usize / 2;
                let mv = *src.add(base + i);
                _mm256_storeu_si256(dst.add(quiet) as *mut __m256i, _mm256_loadu_si256(src.add(base + start) as *const __m256i));
                quiet += i - start;
                *src.add(tactical) = mv;
                tactical += (t >> (2 * i) & 1) as usize;
                start = i + 1;
                stops &= stops - 1;
            }
            _mm256_storeu_si256(dst.add(quiet) as *mut __m256i, _mm256_loadu_si256(src.add(base + start) as *const __m256i));
            quiet += count - start;
            base += 16;
        }
        (tactical, quiet)
    }
}

#[cfg(target_arch = "x86_64")]
pub(crate) mod avx512 {
    use std::arch::x86_64::*;

    /// AVX-512 with 16-bit compress (VBMI2): Ice Lake and later, Zen 4 and later.
    pub(crate) fn available() -> bool {
        // `enabled` = AVX-512F/BW present and not turned off by
        // RUSTDUCK_NO_AVX512, so that switch gives the whole AVX2 path.
        crate::nnue::avx512::enabled() && is_x86_feature_detected!("avx512vbmi2")
    }

    /// VPCOMPRESSW over each 32-square half: all candidate moves of a half
    /// are built in one register and the selected lanes packed to the front,
    /// then stored with one unaligned 64-byte store.
    ///
    /// # Safety
    /// The CPU must support avx512f, avx512bw and avx512vbmi2 (`available()`),
    /// and `dst` must be valid for writes of `targets.count_ones() + 32` `u16`s.
    #[target_feature(enable = "avx512f,avx512bw,avx512vbmi2")]
    #[inline]
    pub(crate) unsafe fn write(dst: *mut u16, targets: u64, base: u16, with_sq: bool) -> usize {
        let lo = targets as u32;
        let hi = (targets >> 32) as u32;
        let n_lo = lo.count_ones() as usize;
        // SAFETY (all loads): TO_FIELD and SQ_FIELD hold 64 u16s = 128 bytes;
        // the loads read bytes 0..64 and 64..128.
        let add = _mm512_set1_epi16(base as i16);
        let (to_lo, to_hi) = unsafe {
            (
                _mm512_loadu_si512(super::TO_FIELD.as_ptr() as *const _),
                _mm512_loadu_si512(super::TO_FIELD.as_ptr().add(32) as *const _),
            )
        };
        let (mut v_lo, mut v_hi) = (_mm512_add_epi16(to_lo, add), _mm512_add_epi16(to_hi, add));
        if with_sq {
            let (sq_lo, sq_hi) = unsafe {
                (
                    _mm512_loadu_si512(super::SQ_FIELD.as_ptr() as *const _),
                    _mm512_loadu_si512(super::SQ_FIELD.as_ptr().add(32) as *const _),
                )
            };
            v_lo = _mm512_add_epi16(v_lo, sq_lo);
            v_hi = _mm512_add_epi16(v_hi, sq_hi);
        }
        // Both halves are always stored: an empty one writes scratch only, and
        // which half has targets is hard to predict.
        // SAFETY: each writes 32 u16s, at dst and at dst + n_lo with n_lo at
        // most the count; dst is valid for count + 32.
        unsafe {
            _mm512_storeu_si512(dst as *mut _, _mm512_maskz_compress_epi16(lo, v_lo));
            _mm512_storeu_si512(dst.add(n_lo) as *mut _, _mm512_maskz_compress_epi16(hi, v_hi));
        }
        n_lo + hi.count_ones() as usize
    }

    /// `split_scalar`, 32 moves at a time.
    ///
    /// # Safety
    /// The CPU must support avx512f, avx512bw and avx512vbmi2 (`available()`),
    /// `src` must hold `n` moves with 32 more slots allocated, and `dst` have
    /// room for `n + 32`.
    #[target_feature(enable = "avx512f,avx512bw,avx512vbmi2")]
    pub(crate) unsafe fn split(src: *mut u16, dst: *mut u16, n: usize, them: u64, skip: u16) -> (usize, usize) {
        let word = |i: u64| _mm512_set1_epi16(((them >> (16 * i)) & 0xffff) as i16);
        let (w0, w1, w2, w3) = (word(0), word(1), word(2), word(3));
        let (one, low) = (_mm512_set1_epi16(1), _mm512_set1_epi16(15));
        let (kinds, bit6, bit7) = (_mm512_set1_epi16(0x7000), _mm512_set1_epi16(1 << 10), _mm512_set1_epi16(1 << 11));
        let (mut tactical, mut quiet, mut i) = (0, 0, 0);
        while i < n {
            // SAFETY: reads and writes stay within the slack stated above, and
            // the write to `src` ends at or before `i + 32`, already read.
            unsafe {
                let live = if n - i >= 32 { u32::MAX } else { (1u32 << (n - i)) - 1 };
                let m = _mm512_loadu_si512(src.add(i) as *const _);
                // Bit of the destination square: `to / 16` picks the word.
                let bit = _mm512_sllv_epi16(one, _mm512_and_si512(_mm512_srli_epi16::<6>(m), low));
                let (hi, top) = (_mm512_test_epi16_mask(m, bit6), _mm512_test_epi16_mask(m, bit7));
                let lower = _mm512_mask_blend_epi16(hi, w0, w1);
                let upper = _mm512_mask_blend_epi16(hi, w2, w3);
                let capture = _mm512_test_epi16_mask(bit, _mm512_mask_blend_epi16(top, lower, upper));
                let kind = _mm512_and_si512(m, kinds);
                let special = _mm512_cmpeq_epi16_mask(kind, _mm512_set1_epi16(0x4000))
                    | _mm512_cmpeq_epi16_mask(kind, _mm512_set1_epi16(0x5000));
                let keep = live & _mm512_cmpneq_epi16_mask(m, _mm512_set1_epi16(skip as i16));
                let t = (capture | special) & keep;
                let q = keep & !t;
                _mm512_storeu_si512(dst.add(quiet) as *mut _, _mm512_maskz_compress_epi16(q, m));
                _mm512_storeu_si512(src.add(tactical) as *mut _, _mm512_maskz_compress_epi16(t, m));
                tactical += t.count_ones() as usize;
                quiet += q.count_ones() as usize;
            }
            i += 32;
        }
        (tactical, quiet)
    }
}

#[cfg(target_arch = "aarch64")]
pub(crate) mod neon {
    use std::arch::aarch64::*;

    /// For each byte value, the positions of its set bits in ascending order,
    /// packed one per byte (unused bytes zero).
    static BYTE_BITS: [u64; 256] = {
        let mut t = [0u64; 256];
        let mut b = 0;
        while b < 256 {
            let mut packed = 0u64;
            let mut k = 0;
            let mut bit = 0;
            while bit < 8 {
                if b & (1 << bit) != 0 {
                    packed |= (bit as u64) << (8 * k);
                    k += 1;
                }
                bit += 1;
            }
            t[b] = packed;
            b += 1;
        }
        t
    };

    /// NEON has no compress instruction, so a table stands in for it: each
    /// non-empty rank byte of `targets` looks up its set-bit positions, which
    /// are widened to 16 bits, turned into 8 candidate moves and stored with
    /// one 16-byte store; the write pointer advances by the byte's popcount.
    ///
    /// # Safety
    /// `dst` must be valid for writes of `targets.count_ones() + 8` `u16`s.
    #[inline(always)]
    pub(crate) unsafe fn write(dst: *mut u16, mut targets: u64, base: u16, with_sq: bool) -> usize {
        let mut n = 0;
        // SAFETY (intrinsics): NEON is part of the aarch64 baseline.
        unsafe {
            let add = vdupq_n_u16(base);
            while targets != 0 {
                let shift = targets.trailing_zeros() & !7;
                let byte = ((targets >> shift) & 0xff) as usize;
                targets &= !(0xffu64 << shift);
                let sq = vaddq_u16(vmovl_u8(vcreate_u8(BYTE_BITS[byte])), vdupq_n_u16(shift as u16));
                let mut v = vaddq_u16(vshlq_n_u16::<6>(sq), add);
                if with_sq {
                    v = vaddq_u16(v, sq);
                }
                // SAFETY: writes 8 u16s at dst + n, n + 8 <= count + 8.
                vst1q_u16(dst.add(n), v);
                n += (byte as u32).count_ones() as usize;
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_matches_a_plain_filter() {
        let mut seed = 5u64;
        for n in 0..219usize {
            for round in 0..8 {
                let them = crate::tt::splitmix64(&mut seed) & crate::tt::splitmix64(&mut seed);
                let all: Vec<u16> = (0..n)
                    .map(|_| {
                        let r = crate::tt::splitmix64(&mut seed);
                        let kind = if r >> 40 & 7 == 0 { (r >> 20) as u16 % 7 } else { 0 };
                        0x8000 | kind << 12 | (r as u16 & 0xfff)
                    })
                    .collect();
                let skip = match round {
                    0 => None,
                    1 => Some(0x8000 | 0x6fff),
                    _ => all.get(crate::tt::splitmix64(&mut seed) as usize % n.max(1)).copied(),
                };
                let tactical = |m: &u16| them >> (m >> 6 & 63) & 1 != 0 || matches!(m >> 12 & 7, 4 | 5);
                let kept: Vec<u16> = all.iter().copied().filter(|&m| Some(m) != skip).collect();
                let (want_t, want_q): (Vec<u16>, Vec<u16>) = kept.iter().partition(|m| tactical(m));

                let mut moves: Vec<Move> = all.iter().map(|&m| Move::from_raw(m)).collect();
                let mut quiets = Vec::new();
                let found = split_tactical(&mut moves, &mut quiets, them, skip.map(Move::from_raw));
                let raw = |v: &[Move]| v.iter().map(|m| m.raw()).collect::<Vec<_>>();
                assert_eq!((raw(&moves), raw(&quiets), found), (want_t.clone(), want_q.clone(), kept.len() < n));

                let (mut src, mut dst) = (all.clone(), vec![0u16; n]);
                // SAFETY: both hold `n` slots.
                let (t, q) = unsafe { split_scalar(src.as_mut_ptr(), dst.as_mut_ptr(), n, them, skip.unwrap_or(0)) };
                assert_eq!((&src[..t], &dst[..q]), (&want_t[..], &want_q[..]));

                #[cfg(target_feature = "avx2")]
                {
                    let (mut src, mut dst) = (all.clone(), vec![0u16; n + 16]);
                    src.resize(n + 16, 0);
                    // SAFETY: both hold `n + 16` slots.
                    let (t, q) = unsafe { split_avx2(src.as_mut_ptr(), dst.as_mut_ptr(), n, them, skip.unwrap_or(0)) };
                    assert_eq!((&src[..t], &dst[..q]), (&want_t[..], &want_q[..]));
                }
            }
        }
    }
}
