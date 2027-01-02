//! Measurement only: a flag on the slider rows of the relations, what stands behind the victim (0 nobody, 1 black, 2 white).
use super::{Codes, Seen};
use crate::bitboard::lines;

#[repr(align(64))]
struct Rays([u64; 8]);
/// North, north-east, north-west, east; then the same from the square on the board turned by 180 degrees.
static RAYS: [Rays; 64] = {
    let mut t = [const { Rays([0; 8]) }; 64];
    let mut i = 0;
    while i < 512 {
        let (s, d) = (i / 8, i % 8);
        let s = if d < 4 { s } else { 63 - s };
        let (df, dr) = [(0, 1), (1, 1), (-1, 1), (1, 0)][d % 4];
        let (mut f, mut r) = ((s % 8) as i32 + df, (s / 8) as i32 + dr);
        while f >= 0 && f < 8 && r < 8 {
            t[i / 8].0[d] |= 1 << (8 * r + f);
            (f, r) = (f + df, r + dr);
        }
        i += 1;
    }
    t
};
/// Bits of the mask of `Two::changed` to rays; by kind of slider, which of its bits count.
const PLACE: [u8; 8] = [0, 1, 4, 5, 2, 3, 6, 7];
const SLIDES: [u8; 16] = {
    let mut t = [0; 16];
    let mut i = 0;
    while i < 8 {
        let diagonal = matches!(PLACE[i] % 4, 1 | 2);
        t[if diagonal { 2 } else { 3 }] |= 1 << i;
        t[4] |= 1 << i;
        i += 1;
    }
    (t[10], t[11], t[12]) = (t[2], t[3], t[4]);
    t
};

/// A slider on `s` whose flag for the victim on `v` changed.
#[derive(Clone, Copy)]
pub(super) struct Flip {
    pub(super) s: u8,
    pub(super) v: u8,
    pub(super) was: u8,
    pub(super) is: u8,
}

/// What stands behind `v` as the slider on `s` sees it; 0 for other pieces.
#[inline(always)]
pub(super) fn class(codes: &Codes, occ: u64, white: u64, s: usize, v: usize) -> usize {
    let (s, v) = (s & 63, v & 63);
    let [slanted, straight] = lines(v);
    // The line both stand on: those through `v` and through `s` meet in the squares of it, `v` and `s` left out, and
    // elsewhere off it; so by direction instead.
    let (df, dr) = ((v & 7) as i32 - (s & 7) as i32, (v >> 3) as i32 - (s >> 3) as i32);
    let line = if df == 0 { straight & 0x0101_0101_0101_0101 << (v & 7) } else if dr == 0 { straight & 0xFF << (v & 56) } else { slanted & if df == dr { DIAG[v] } else { !DIAG[v] } };
    let on = line & occ;
    let up = on & (!0 << v);
    let down = on & !(!0 << v);
    let up = up & up.wrapping_neg();
    let down = if down == 0 { 0 } else { 1 << (63 - down.leading_zeros()) };
    let bit = if v > s { up } else { down };
    let slides = SLIDES[codes[s] as usize & 15] != 0;
    if slides { (bit != 0) as usize + (bit & white != 0) as usize } else { 0 }
}
static DIAG: [u64; 64] = {
    let mut t = [0; 64];
    let mut i = 0;
    while i < 64 * 64 {
        let (a, b) = (i / 64, i % 64);
        if (b % 8) as i32 - (a % 8) as i32 == (b / 8) as i32 - (a / 8) as i32 {
            t[a] |= 1 << b;
        }
        i += 1;
    }
    t
};

/// The victims that stay a slider's but whose flag changed; returns how many.
#[inline(always)]
pub(super) fn flips(old: &Seen, new: &Seen, at: u64, out: &mut [std::mem::MaybeUninit<Flip>; 65]) -> usize {
    use std::arch::x86_64::*;
    let (mut x, mut y) = (0, at);
    while y != 0 {
        let to = lines(y.trailing_zeros() as usize);
        x |= to[0] & new.sliders[0] | to[1] & new.sliders[1];
        y &= y - 1;
    }
    x &= !at;
    let mut n = 0;
    // SAFETY: AVX2 is enabled for the whole build; squares index the tables; at most 64 victims change.
    unsafe {
        let all = _mm256_set_epi64x(new.white as i64, old.white as i64, new.occ as i64, old.occ as i64);
        let order = _mm256_setr_epi8(7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11, 10, 9, 8);
        let bits = _mm256_setr_epi8(0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15, 0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15);
        let low = _mm256_set1_epi8(15);
        let t = _mm256_shuffle_epi8(all, order);
        let (lo, hi) = (_mm256_shuffle_epi8(bits, _mm256_and_si256(t, low)), _mm256_shuffle_epi8(bits, _mm256_and_si256(_mm256_srli_epi16::<4>(t), low)));
        let turned = _mm256_or_si256(_mm256_slli_epi16::<4>(lo), hi);
        let four = |x| [_mm256_permute4x64_epi64::<0>(x), _mm256_permute4x64_epi64::<0x55>(x), _mm256_permute4x64_epi64::<0xAA>(x), _mm256_permute4x64_epi64::<0xFF>(x)];
        let boards = [four(all), four(turned)];
        let zero = _mm256_setzero_si256();
        let lowest = |x| _mm256_and_si256(x, _mm256_sub_epi64(zero, x));
        while x != 0 {
            let s = x.trailing_zeros() as usize;
            x &= x - 1;
            let differs = |h: usize| {
                let b = &boards[h];
                let ray = _mm256_load_si256((RAYS[s].0.as_ptr() as *const __m256i).add(h));
                let two = |occ| {
                    let on = _mm256_and_si256(ray, occ);
                    let first = lowest(on);
                    (first, lowest(_mm256_xor_si256(on, first)))
                };
                let ((f0, s0), (f1, s1)) = (two(b[0]), two(b[1]));
                let none = _mm256_xor_si256(_mm256_cmpeq_epi64(s0, zero), _mm256_cmpeq_epi64(s1, zero));
                let black = _mm256_xor_si256(_mm256_cmpeq_epi64(_mm256_and_si256(s0, b[2]), zero), _mm256_cmpeq_epi64(_mm256_and_si256(s1, b[3]), zero));
                _mm256_castsi256_ps(_mm256_and_si256(_mm256_cmpeq_epi64(f0, f1), _mm256_or_si256(none, black)))
            };
            let m = _mm256_movemask_ps(_mm256_shuffle_ps::<0b10_00_10_00>(differs(0), differs(1))) as usize;
            let mut m = m & SLIDES[new.codes[s] as usize & 15] as usize;
            while m != 0 {
                let d = PLACE[m.trailing_zeros() as usize & 7] as usize;
                m &= m - 1;
                let turn = |x: u64| if d < 4 { x } else { x.reverse_bits() };
                let less = |x: u64| x & x.wrapping_sub(1);
                let ray = RAYS[s].0[d];
                let (a, b) = (ray & turn(old.occ), ray & turn(new.occ));
                let back = (d >> 2) * 63;
                let v = a.trailing_zeros() as usize ^ back;
                let of = |on: u64, white: u64| {
                    let t = less(on);
                    let bit = t & t.wrapping_neg();
                    (bit != 0) as u8 + (bit & turn(white) != 0) as u8
                };
                out[n].write(Flip { s: s as u8, v: v as u8 & 63, was: of(a, old.white), is: of(b, new.white) });
                // Not if the victim is another piece now, then the relation is in the lists already; nor for kings.
                n += (new.victims & !at) as usize >> (v & 63) & 1;
            }
        }
    }
    n
}
