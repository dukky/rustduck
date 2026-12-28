//! Relation inputs (nets trained with `--rel full --rel-width N`, docs/net-inputs-1226.md on branch net-inputs-1226):
//! one feature per pair of pieces (A, V) where A's plain attack set (current occupancy, no x-rays, no pins) holds V's
//! square, by both colours, kinds and squares; V is no king. The rows go to the first `COLS / 2` neurons of both halves
//! of the accumulator, so into whole pair products. Squares and colours are seen from each perspective, mirrored with
//! its king; the king buckets do not apply.
//!
//! Their sums are kept apart from the accumulators (`Extra`) and added on the way to the activation: a change of king
//! bucket, which rebuilds an accumulator, leaves them alone. A position evaluated starts from the sums of the most
//! similar one of a few evaluated lately (`State::base`), above or below it or beside it in the tree, finds the
//! relations that went and came by comparing attack sets, square by square, and adds and subtracts their rows. If a
//! king is on the other half of the board there, its side starts instead from the last position that side rebuilt with
//! its king on this half (`State::entries`).
//!
//! Rows are stored in bytes, the few with larger values in words.

use crate::bitboard::{king_attacks, knight_attacks, pawn_attackers, BoardBB};
#[cfg(not(target_feature = "avx2"))]
use crate::bitboard::{bishop_attacks, rook_attacks};
use crate::hugemem::HugeBuf;
use crate::movegen::ThreatMaps;
use crate::nnue::head::lane;
use crate::nnue::H;
use crate::Piece;

/// The trainer's `--rel-width`.
pub(crate) const COLS: usize = 512;
/// Whether rows may hold values beyond a byte. Not those of nets trained with `--rel-clip 127`.
const LARGE: bool = false;
const _: () = assert!(COLS % 128 == 0 && COLS <= H);

const fn reach(kind: usize, s: usize) -> u64 {
    let (mut m, mut t) = (0u64, 0);
    let (f, r) = ((s % 8) as i32, (s / 8) as i32);
    while t < 64 {
        let (df, dr) = ((t % 8) as i32 - f, (t / 8) as i32 - r);
        let (af, ar) = (df.abs(), dr.abs());
        let diag = af == ar && af > 0;
        let line = (af == 0) != (ar == 0);
        let on = match kind {
            0 => af == 1 && dr == 1 && r > 0 && r < 7,
            6 => af == 1 && dr == -1 && r > 0 && r < 7,
            1 => af * ar == 2,
            2 => diag,
            3 => line,
            4 => diag || line,
            _ => (diag || line) && af <= 1 && ar <= 1,
        };
        if on {
            m |= 1 << t;
        }
        t += 1;
    }
    m
}

/// (From, to) pairs of one colour's pieces on an empty board; there is a row for each of them, each colour and each of
/// the ten victims.
const PAIRS: usize = 3752;
const ROWS: usize = 2 * PAIRS * 10;
/// Bytes of the rows in a net file, behind the net.
pub(crate) const BYTES: usize = ROWS * COLS * 2;

/// Per attacker (`Codes`, colour 0 = the perspective's own) and its square: the squares it reaches on an empty board, and
/// the row of its first pair in the file, which has ten rows for each of these squares in turn (`VICTIM`).
#[derive(Clone, Copy)]
struct From {
    reach: u64,
    row: u32,
}
static FROM: [[From; 64]; 16] = {
    let mut t = [[From { reach: 0, row: 0 }; 64]; 16];
    let mut c = 0;
    while c < 2 {
        let (mut k, mut n) = (0, 0);
        while k < 6 {
            let mut s = 0;
            while s < 64 {
                let m = reach(if c == 1 && k == 0 { 6 } else { k }, s);
                t[c * 8 + k][s] = From { reach: m, row: ((c * PAIRS) as u32 + n) * 10 };
                n += m.count_ones();
                s += 1;
            }
            k += 1;
        }
        assert!(n as usize == PAIRS);
        c += 1;
    }
    t
};
/// Colour (0 = the perspective's own) * 5 + kind, by code.
const VICTIM: [u8; 16] = [0, 1, 2, 3, 4, 0, 0, 0, 5, 6, 7, 8, 9, 0, 0, 0];

/// The file's row of an attacker and a victim, seen from one perspective.
#[inline(always)]
fn file_row(code: usize, a: usize, victim: usize, v: usize) -> usize {
    let f = &FROM[code & 15][a & 63];
    f.row as usize + (f.reach & !(!0u64 << (v & 63))).count_ones() as usize * 10 + VICTIM[victim & 15] as usize
}

/// A part of an accumulator: what the relations add to one perspective. On x86 the lanes `0..COLS` (`lane`),
/// elsewhere the first `COLS / 2` lanes of both halves.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub(crate) struct Extra(pub(crate) [i16; COLS]);

impl Extra {
    pub(crate) const ZERO: Extra = Extra([0; COLS]);

    /// Where the lanes from `o` on lie in here, if they do.
    #[inline(always)]
    pub(crate) const fn at(o: usize) -> Option<usize> {
        if cfg!(target_arch = "x86_64") {
            if o < COLS { Some(o) } else { None }
        } else if o < COLS / 2 {
            Some(o)
        } else if o >= H / 2 && o < H / 2 + COLS / 2 {
            Some(o - H / 2 + COLS / 2)
        } else {
            None
        }
    }

    /// The accumulator with this part.
    pub(crate) fn plus(&self, acc: &[i16; H]) -> [i16; H] {
        let mut v = *acc;
        let n = if cfg!(target_arch = "x86_64") { COLS } else { COLS / 2 };
        v[..n].iter_mut().zip(&self.0).for_each(|(v, x)| *v = v.wrapping_add(*x));
        if n < COLS {
            v[H / 2..H / 2 + n].iter_mut().zip(&self.0[n..]).for_each(|(v, x)| *v = v.wrapping_add(*x));
        }
        v
    }
}

/// With AVX2 a row's bytes are read as 16-bit words: value `o + j` of 64 is the low byte of word `j`, plus 128, and
/// value `o + 32 + j` the high byte. So one addition per vector sums `low + 256 * high`, a shift and another one the
/// high bytes, and the low ones are what is left: fewer steps than widening every byte.
const WORDS: bool = cfg!(all(target_arch = "x86_64", target_feature = "avx2"));
const fn place(c: usize) -> usize {
    if WORDS { c / 64 * 64 + c % 32 * 2 + c % 64 / 32 } else { c }
}

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Line([u8; 64]);

/// The rows of an update, as the bytes they start at: of `Rows::w` to subtract and to add, and of `Rows::wide` to add.
#[derive(Clone, Copy)]
struct Found<'a> {
    subs: &'a [u32],
    adds: &'a [u32],
    wide: &'a [u32],
}

#[derive(Clone)]
pub(crate) struct Rows {
    /// In the order of the file, or in `fast::row`'s.
    w: HugeBuf<Line>,
    /// Which rows hold values beyond a byte, 64 rows an entry, and how many do before these 64.
    large: Vec<(u64, u64)>,
    /// Those rows, each negated and then as it is. With `WORDS`, `low + 256 * high` stands in the place of a `low`.
    wide: HugeBuf<[i16; COLS]>,
    /// Whether there are none.
    no_large: bool,
}

/// Where a relation's row is in `Rows`.
fn row(code: usize, a: usize, victim: usize, v: usize) -> usize {
    #[cfg(target_arch = "x86_64")]
    if fast::enabled() {
        return fast::row(code, a, victim, v);
    }
    file_row(code, a, victim, v)
}

impl Rows {
    /// From the bytes after the net. `slot(q)`: the place of the file's pair `q` in the engine's order.
    pub(crate) fn from_bytes(b: &[u8], slot: impl Fn(usize) -> usize) -> Result<Self, String> {
        if b.len() != BYTES {
            return Err("not the rows of a --rel net".into());
        }
        let mut to = [0usize; COLS];
        for (j, to) in to.iter_mut().enumerate() {
            let q = slot(j % (COLS / 2));
            match Extra::at(lane(j / (COLS / 2) * (H / 2) + q)) {
                Some(c) => *to = c,
                None => return Err("the neuron order takes a relation column out of its half's first".into()),
            }
        }
        // (Row here, row in the file.)
        let mut order = Vec::with_capacity(ROWS);
        for (code, from) in FROM.iter().enumerate() {
            for (a, f) in from.iter().enumerate() {
                for v in (0..64).filter(|v| f.reach >> v & 1 == 1) {
                    for victim in [0, 1, 2, 3, 4, 8, 9, 10, 11, 12] {
                        order.push((row(code, a, victim, v), file_row(code, a, victim, v)));
                    }
                }
            }
        }
        order.sort_unstable();
        let rows = (order[ROWS - 1].0 + 1).next_multiple_of(64);
        let mut large = vec![(0u64, 0u64); rows / 64];
        let read = |file: usize| {
            let mut v = [0i16; COLS];
            for (j, &c) in to.iter().enumerate() {
                let i = 2 * (file * COLS + j);
                v[c] = i16::from_le_bytes([b[i], b[i + 1]]);
            }
            v
        };
        let is_large = |v: &[i16; COLS]| v.iter().any(|&v| v != v as i8 as i16);
        for &(r, file) in &order {
            large[r / 64].0 |= (is_large(&read(file)) as u64) << (r % 64);
        }
        let mut n = 0;
        for (mask, before) in &mut large {
            *before = n;
            n += mask.count_ones() as u64;
        }
        if n > 0 && !LARGE {
            return Err(format!("{n} relation rows hold values beyond a byte"));
        }
        // SAFETY: all-zero is valid for both.
        let (mut w, mut wide) = unsafe { (crate::nnue::head::hot_table::<Line>(rows * COLS / 64), crate::nnue::head::hot_table::<[i16; COLS]>(2 * n as usize)) };
        // SAFETY: as many bytes were allocated.
        let bytes = unsafe { std::slice::from_raw_parts_mut(w.as_mut_ptr() as *mut u8, rows * COLS) };
        let mut n = 0;
        for (r, file) in order {
            let v = read(file);
            for (c, &v) in v.iter().enumerate() {
                bytes[r * COLS + place(c)] = v as u8 ^ if WORDS && place(c) % 2 == 0 { 0x80 } else { 0 };
            }
            if large[r / 64].0 >> (r % 64) & 1 == 1 {
                for (k, sign) in [-1i16, 1].into_iter().enumerate() {
                    for (c, to) in wide[n + k].iter_mut().enumerate() {
                        *to = (sign * v[c]).wrapping_add(if WORDS && c & 32 == 0 { (sign * v[c + 32]) << 8 } else { 0 });
                    }
                }
                n += 2;
            }
        }
        Ok(Rows { w, large, wide, no_large: n == 0 })
    }

    /// `dst = src - Σ subs + Σ adds + Σ wide` (wrapping).
    ///
    /// # Safety
    /// Both must be valid; they may be the same.
    #[inline(always)]
    unsafe fn sum(&self, src: *const Extra, dst: *mut Extra, l: Found) {
        let (w, x) = (self.w.as_ptr() as *const u8, self.wide.as_ptr() as *const u8);
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        // SAFETY: the rows are `COLS` bytes each (`Lists`), and the CPU features are checked or the build's.
        unsafe {
            if crate::nnue::head::kernels::pw512() != 0 {
                sum512(w, x, src, dst, l)
            } else {
                sum256(w, x, src, dst, l)
            }
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: the rows are `COLS` bytes each (`Lists`); NEON is baseline.
        unsafe {
            sum_neon(w, x, src, dst, l)
        }
        #[cfg(not(any(target_arch = "aarch64", all(target_arch = "x86_64", target_feature = "avx2"))))]
        // SAFETY: per the caller.
        unsafe {
            sum_plain(w, x, src, dst, l)
        }
    }
}

/// `Rows::sum`, portable (tests: the reference).
#[allow(dead_code)]
unsafe fn sum_plain(w: *const u8, x: *const u8, src: *const Extra, dst: *mut Extra, l: Found) {
    // SAFETY: per the caller.
    let dst = unsafe {
        *dst = *src;
        &mut *dst
    };
    for (rows, sign) in [(l.adds, 1i16), (l.subs, -1)] {
        for &r in rows {
            // SAFETY: a row is `COLS` bytes.
            let r = unsafe { std::slice::from_raw_parts(w.add(r as usize), COLS) };
            for (c, d) in dst.0.iter_mut().enumerate() {
                let p = place(c);
                *d = d.wrapping_add(sign * (r[p] ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 }) as i8 as i16);
            }
        }
    }
    for &r in l.wide {
        // SAFETY: a row is `COLS` words.
        let r = unsafe { std::slice::from_raw_parts(x.add(r as usize) as *const i16, COLS) };
        for (c, d) in dst.0.iter_mut().enumerate() {
            *d = d.wrapping_add(if WORDS && c & 32 == 0 { r[c].wrapping_sub(r[c + 32] << 8) } else { r[c] });
        }
    }
}

/// Every row of a list. The pointer's origin is hidden, so the loop is not unrolled behind a branch on its length.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
macro_rules! each {
    ($w:ident, $rows:expr, $r:ident, $body:block) => {
        let (mut p, end) = ($rows.as_ptr(), $rows.as_ptr().add($rows.len()));
        while p != end {
            let $r = $w.add(*p as usize);
            $body
            p = p.add(1);
            std::arch::asm!("/* {0} */", inout(reg) p, options(pure, nomem, nostack, preserves_flags));
        }
    };
}

/// 256 columns (or 512) a walk over the rows.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[target_feature(enable = "avx512f,avx512bw")]
unsafe fn sum512(w: *const u8, x: *const u8, src: *const Extra, dst: *mut Extra, l: Found) {
    use std::arch::x86_64::*;
    const N: usize = if COLS >= 512 { 8 } else { COLS / 64 };
    // SAFETY: AVX-512BW is enabled; offsets stay below `COLS`.
    unsafe {
        let bias = _mm512_set1_epi16(((l.adds.len() as i32 - l.subs.len() as i32) * 128) as i16);
        for o in (0..COLS).step_by(64 * N) {
            let mut all = [_mm512_setzero_si512(); N];
            let mut hi = all;
            macro_rules! row {
                ($r:expr, $op:ident) => {
                    for q in 0..N {
                        let v = _mm512_load_si512($r.add(o + 64 * q) as *const __m512i);
                        all[q] = $op(all[q], v);
                        hi[q] = $op(hi[q], _mm512_srai_epi16::<8>(v));
                    }
                };
            }
            each!(w, l.adds, r, { row!(r, _mm512_add_epi16) });
            each!(w, l.subs, r, { row!(r, _mm512_sub_epi16) });
            each!(x, if LARGE { l.wide } else { &[] }, r, {
                for q in 0..N {
                    let p = r.add(2 * o + 128 * q) as *const __m512i;
                    all[q] = _mm512_add_epi16(all[q], _mm512_load_si512(p));
                    hi[q] = _mm512_add_epi16(hi[q], _mm512_load_si512(p.add(1)));
                }
            });
            for q in 0..N {
                let lo = _mm512_sub_epi16(_mm512_sub_epi16(all[q], _mm512_slli_epi16::<8>(hi[q])), bias);
                for (k, v) in [lo, hi[q]].into_iter().enumerate() {
                    let at = o + 64 * q + 32 * k;
                    let v = _mm512_add_epi16(v, _mm512_load_si512((src as *const i16).add(at) as *const __m512i));
                    _mm512_store_si512((dst as *mut i16).add(at) as *mut __m512i, v);
                }
            }
        }
    }
}

/// 128 columns a walk over the rows.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[inline(never)]
unsafe fn sum256(w: *const u8, x: *const u8, src: *const Extra, dst: *mut Extra, l: Found) {
    use std::arch::x86_64::*;
    // SAFETY: AVX2 is enabled for the whole build; offsets stay below `COLS`.
    unsafe {
        let bias = _mm256_set1_epi16(((l.adds.len() as i32 - l.subs.len() as i32) * 128) as i16);
        for o in (0..COLS).step_by(128) {
            let mut all = [_mm256_setzero_si256(); 4];
            let mut hi = all;
            macro_rules! row {
                ($r:expr, $op:ident) => {
                    for q in 0..4 {
                        let v = _mm256_load_si256($r.add(o + 32 * q) as *const __m256i);
                        all[q] = $op(all[q], v);
                        hi[q] = $op(hi[q], _mm256_srai_epi16::<8>(v));
                    }
                };
            }
            each!(w, l.adds, r, { row!(r, _mm256_add_epi16) });
            each!(w, l.subs, r, { row!(r, _mm256_sub_epi16) });
            each!(x, if LARGE { l.wide } else { &[] }, r, {
                for q in 0..4 {
                    let p = (r.add(2 * o) as *const __m256i).add(q / 2 * 4 + q % 2);
                    all[q] = _mm256_add_epi16(all[q], _mm256_load_si256(p));
                    hi[q] = _mm256_add_epi16(hi[q], _mm256_load_si256(p.add(2)));
                }
            });
            for q in 0..4 {
                let lo = _mm256_sub_epi16(_mm256_sub_epi16(all[q], _mm256_slli_epi16::<8>(hi[q])), bias);
                for (k, v) in [lo, hi[q]].into_iter().enumerate() {
                    let at = o + q / 2 * 64 + q % 2 * 16 + 32 * k;
                    let v = _mm256_add_epi16(v, _mm256_load_si256((src as *const i16).add(at) as *const __m256i));
                    _mm256_store_si256((dst as *mut i16).add(at) as *mut __m256i, v);
                }
            }
        }
    }
}

/// 128 columns a walk over the rows.
#[cfg(target_arch = "aarch64")]
unsafe fn sum_neon(w: *const u8, x: *const u8, src: *const Extra, dst: *mut Extra, l: Found) {
    use std::arch::aarch64::*;
    // SAFETY: NEON is baseline; offsets stay below `COLS`.
    unsafe {
        for o in (0..COLS).step_by(128) {
            let mut v: [int16x8_t; 16] = std::array::from_fn(|q| vld1q_s16((src as *const i16).add(o + 8 * q)));
            for &r in l.adds {
                let r = w.add(r as usize);
                for q in 0..8 {
                    let b = vld1q_s8(r.add(o + 16 * q) as *const i8);
                    v[2 * q] = vaddw_s8(v[2 * q], vget_low_s8(b));
                    v[2 * q + 1] = vaddw_high_s8(v[2 * q + 1], b);
                }
            }
            for &r in l.subs {
                let r = w.add(r as usize);
                for q in 0..8 {
                    let b = vld1q_s8(r.add(o + 16 * q) as *const i8);
                    v[2 * q] = vsubw_s8(v[2 * q], vget_low_s8(b));
                    v[2 * q + 1] = vsubw_high_s8(v[2 * q + 1], b);
                }
            }
            for &r in l.wide {
                let r = x.add(r as usize) as *const i16;
                for (q, v) in v.iter_mut().enumerate() {
                    *v = vaddq_s16(*v, vld1q_s16(r.add(o + 8 * q)));
                }
            }
            for (q, v) in v.into_iter().enumerate() {
                vst1q_s16((dst as *mut i16).add(o + 8 * q), v);
            }
        }
    }
}

/// Start loading a row. A hint.
#[inline(always)]
fn prefetch(p: *const u8) {
    #[cfg(target_arch = "x86_64")]
    for i in 0..COLS / 64 {
        // SAFETY: a hint.
        unsafe { std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(p.wrapping_add(64 * i) as *const i8) };
    }
    #[cfg(target_arch = "aarch64")]
    for i in 0..COLS / 128 {
        // SAFETY: PRFM is a hint; it never faults or writes memory.
        unsafe { std::arch::asm!("prfm pldl1keep, [{0}]", in(reg) p.wrapping_add(128 * i), options(nostack, readonly, preserves_flags)) };
    }
    #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
    let _ = p;
}

/// By square: colour * 8 + kind; anything where there is no piece.
type Codes = [u8; 64];
const _: () = assert!(std::mem::size_of::<Option<Piece>>() == 2 && std::mem::offset_of!(Piece, color) == 0 && std::mem::offset_of!(Piece, kind) == 1);

#[inline(always)]
fn codes(squares: &[Option<Piece>; 64], out: &mut Codes) {
    #[cfg(target_arch = "x86_64")]
    if fast::enabled() {
        // SAFETY: the CPU features were checked.
        return unsafe { fast::codes(squares, out) };
    }
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; a square is two bytes, colour and kind (asserted above).
    unsafe {
        use std::arch::x86_64::*;
        let k = _mm256_set1_epi16(i16::from_le_bytes([8, 1]));
        let two = |i: usize| _mm256_maddubs_epi16(_mm256_loadu_si256((squares.as_ptr() as *const __m256i).add(i)), k);
        for i in 0..2 {
            let v = _mm256_permute4x64_epi64::<0b11_01_10_00>(_mm256_packus_epi16(two(2 * i), two(2 * i + 1)));
            _mm256_storeu_si256((out.as_mut_ptr() as *mut __m256i).add(i), v);
        }
    }
    #[cfg(not(target_feature = "avx2"))]
    for (c, p) in out.iter_mut().zip(squares) {
        *c = p.map_or(0, |p| p.color as u8 * 8 + p.kind as u8);
    }
}

/// A position evaluated, as far as the next update needs it.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Seen {
    /// Attack sets of the pieces by square. Empty squares hold anything; without AVX-512 (`fast`) so do pawns' and
    /// kings', which need no memory.
    att: [u64; 64],
    codes: Codes,
    occ: u64,
    /// What a relation can point at: all but the kings.
    victims: u64,
    /// Whether each perspective's king is on files e-h.
    mirror: [bool; 2],
}

impl Seen {
    const EMPTY: Seen = Seen { att: [0; 64], codes: [0; 64], occ: 0, victims: 0, mirror: [false; 2] };
}

/// The last two positions evaluated on a ply, and the sums of the later one, `seen[last]`.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Ply {
    sum: [Extra; 2],
    seen: [Seen; 2],
    last: usize,
}

impl Ply {
    const EMPTY: Ply = Ply { sum: [Extra::ZERO; 2], seen: [Seen::EMPTY; 2], last: 0 };

    #[inline(always)]
    fn last(&self) -> &Seen {
        &self.seen[self.last & 1]
    }
}

/// Rows to subtract and to add, as the bytes they start at: a position has at most 8 relations for each of 64 squares.
struct Lists {
    /// As they are found, per perspective: `gone` rows to subtract, then up to `n` those to add.
    row: [[u32; 2 * LIST + 32]; 2],
    gone: usize,
    n: usize,
    /// The same without the large ones (`small_gone` of `n_small` to subtract), and these (`wide`).
    small: [[u32; 2 * LIST]; 2],
    small_gone: [usize; 2],
    n_small: [usize; 2],
    wide: [[u32; 2 * LIST]; 2],
    n_wide: [usize; 2],
}
const LIST: usize = 8 * 64;

impl Lists {
    fn new() -> Box<Self> {
        Box::new(Lists { row: [[0; 2 * LIST + 32]; 2], gone: 0, n: 0, small: [[0; 2 * LIST]; 2], small_gone: [0; 2], n_small: [0; 2], wide: [[0; 2 * LIST]; 2], n_wide: [0; 2] })
    }
}

/// The relation sums of an `NnueState`, and what sides start from whose king crossed the middle.
pub(crate) struct State {
    /// One per ply of its stack.
    plies: HugeBuf<Ply>,
    /// `[perspective][king on files e-h]`: the last position the side was rebuilt for, and its sums.
    entries: Box<[[(Extra, Seen); 2]; 2]>,
    lists: Box<Lists>,
}
// SAFETY: the pointers in `lists` are only used within one `update`.
unsafe impl Send for State {}

impl Clone for State {
    fn clone(&self) -> Self {
        State { plies: self.plies.clone(), entries: self.entries.clone(), lists: Lists::new() }
    }
}

/// Both colours' attacks as `movegen::threat_maps` gives them, by colour.
pub(crate) type Maps = [ThreatMaps; 2];
pub(crate) const NO_MAPS: Maps = [ThreatMaps { pawn: 0, minor: 0, rook: 0, all: 0 }; 2];

impl State {
    /// `used`: whether the net has relations.
    pub(crate) fn new(used: bool) -> Self {
        let mut s = State {
            // SAFETY: no elements.
            plies: unsafe { HugeBuf::zeroed(0) },
            entries: Box::new([[(Extra::ZERO, Seen::EMPTY); 2]; 2]),
            lists: Lists::new(),
        };
        if used {
            s.grow(8);
        }
        s
    }

    #[cold]
    fn grow(&mut self, n: usize) {
        // SAFETY: all-zero is a valid `Ply` (squares hold pieces), and the new ones are overwritten.
        let mut more = unsafe { HugeBuf::<Ply>::zeroed(n) };
        more[..self.plies.len()].copy_from_slice(&self.plies);
        more[self.plies.len()..].fill(Ply::EMPTY);
        self.plies = more;
    }

    /// Both perspectives' sums of ply `top`, once `update` has worked them out.
    #[inline(always)]
    pub(crate) fn sums(&self, top: usize) -> &[Extra; 2] {
        &self.plies[top].sum
    }

    /// Works out ply `top`, whose board is `b`. `known`: the last ply below it whose sums are those of its board, if
    /// any. `mirror`: whether each perspective's king is on files e-h.
    #[inline(never)]
    pub(crate) fn update(&mut self, rows: &Rows, b: &BoardBB, squares: &[Option<Piece>; 64], top: usize, known: Option<usize>, mirror: [bool; 2], maps: &mut Maps) {
        // One more than there are plies: `base` looks at the one above, too.
        if top + 1 >= self.plies.len() {
            self.grow(2 * (top + 2));
        }
        let plies = self.plies.as_mut_ptr();
        // SAFETY (this and the uses below): `top`, `top + 1` and `known` are plies of the stack; nothing else refers to
        // them, and what is written, `new` and the sums of `top`, is read only as `Rows::sum` allows.
        let ply = unsafe { plies.add(top) };
        let new = unsafe { &mut (*ply).seen[((*ply).last & 1) ^ 1] };
        new.occ = b.occ[0] | b.occ[1];
        new.victims = new.occ & !(b.pieces[0][5] | b.pieces[1][5]);
        codes(squares, &mut new.codes);
        new.mirror = mirror;
        attack_sets(b, new, maps);
        let new = &*new;
        // Start from the position with fewer squares changed: the last one known below, or the last one on this ply.
        let (mut from, mut old) = unsafe { (ply as *const Ply, &(*ply).seen[(*ply).last & 1]) };
        if let Some(k) = known {
            let below = &self.plies[k];
            if changed(below.last(), new).count_ones() < changed(old, new).count_ones() {
                (from, old) = (below, below.last());
            }
        }
        let flip = [0, 1].map(|p| if mirror[p] { 7 } else { 0 } ^ if p == 1 { 56 } else { 0 });
        let l = &mut *self.lists;
        let same = [0, 1].map(|p| old.mirror[p] == mirror[p]);
        if same != [false; 2] {
            differences(rows, b, old, new, flip, l);
            for p in 0..2 {
                if same[p] {
                    unsafe { l.apply(rows, p, &raw const (*from).sum[p], &raw mut (*ply).sum[p]) };
                }
            }
        }
        for p in 0..2 {
            if !same[p] {
                crate::cold_path();
                let (sum, seen) = &mut self.entries[p][mirror[p] as usize];
                differences(rows, b, seen, new, flip, l);
                unsafe {
                    l.apply(rows, p, sum, sum);
                    (*ply).sum[p] = *sum;
                }
                *seen = *new;
            }
        }
        unsafe { (*ply).last ^= 1 };
    }
}

impl Lists {
    /// `to = from` with this list's changes, for perspective `p`. Safe as `Rows::sum`.
    #[inline(always)]
    unsafe fn apply(&self, rows: &Rows, p: usize, from: *const Extra, to: *mut Extra) {
        if !LARGE || rows.no_large {
            let (subs, adds) = self.row[p][..self.n].split_at(self.gone);
            // SAFETY: per the caller.
            return unsafe { rows.sum(from, to, Found { subs, adds, wide: &[] }) };
        }
        let (subs, adds) = self.small[p][..self.n_small[p]].split_at(self.small_gone[p]);
        // SAFETY: per the caller.
        unsafe { rows.sum(from, to, Found { subs, adds, wide: &self.wide[p][..self.n_wide[p]] }) };
    }

    /// Once the rows are found: starts loading them and sorts out the large ones.
    #[inline(always)]
    fn listed(&mut self, rows: &Rows) {
        assert!(self.gone <= self.n && self.n <= 2 * LIST);
        let (w, x) = (rows.w.as_ptr() as *const u8, rows.wide.as_ptr() as *const u8);
        if !LARGE || rows.no_large {
            for p in 0..2 {
                self.row[p][..self.n].iter().for_each(|&at| prefetch(w.wrapping_add(at as usize)));
            }
            return;
        }
        for p in 0..2 {
            let (mut n, mut wide, mut gone) = (0, 0, 0);
            for i in 0..self.n {
                let to_add = i >= self.gone;
                // SAFETY: neither list outgrows `n`; there is an entry for every 64 rows.
                unsafe {
                    let at = *self.row[p].get_unchecked(i);
                    let row = at as usize / COLS;
                    let &(mask, before) = rows.large.get_unchecked(row >> 6);
                    let nth = before as usize + (mask & !(!0u64 << (row & 63))).count_ones() as usize;
                    let large = (mask >> (row & 63) & 1) as usize;
                    let other = (2 * nth + to_add as usize) * 2 * COLS;
                    // Not `if`: a branch on `large` is hard to predict.
                    let here = w.wrapping_add(at as usize);
                    prefetch(here.wrapping_add((x.wrapping_add(other) as usize).wrapping_sub(here as usize) & large.wrapping_neg()));
                    *self.small[p].get_unchecked_mut(n) = at;
                    *self.wide[p].get_unchecked_mut(wide) = other as u32;
                    n += 1 - large;
                    wide += large;
                    gone += (1 - large) & !to_add as usize;
                }
            }
            (self.n_small[p], self.small_gone[p], self.n_wide[p]) = (n, gone, wide);
        }
    }
}

const NOT_A: u64 = !0x0101_0101_0101_0101;
const NOT_H: u64 = !0x8080_8080_8080_8080;

/// Fills `new.att` (see there) and `maps`.
#[inline(always)]
fn attack_sets(b: &BoardBB, new: &mut Seen, maps: &mut Maps) {
    #[cfg(target_arch = "x86_64")]
    if fast::enabled() {
        // SAFETY: the CPU features were checked.
        return unsafe { fast::attack_sets(b, new, maps) };
    }
    attack_sets_plain(b, new, maps);
}

fn attack_sets_plain(b: &BoardBB, new: &mut Seen, maps: &mut Maps) {
    let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
    let occ = new.occ;
    let mut hit = [[0u64; 3]; 2];
    let mut x = both(1);
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let a = knight_attacks(s);
        new.att[s] = a;
        hit[(b.occ[1] >> s & 1) as usize][0] |= a;
    }
    let (diag, ortho) = (both(2) | both(4), both(3) | both(4));
    x = diag | ortho;
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let k = (diag >> s & 1 | (ortho >> s & 1) << 1) as usize;
        #[cfg(target_feature = "avx2")]
        let a = crate::bitboard::slider_attacks(s, k, occ);
        #[cfg(not(target_feature = "avx2"))]
        let a = if k & 1 != 0 { bishop_attacks(s, occ) } else { 0 } | if k & 2 != 0 { rook_attacks(s, occ) } else { 0 };
        new.att[s] = a;
        hit[(b.occ[1] >> s & 1) as usize][k - 1] |= a;
    }
    fill_maps(b, hit, maps);
}

/// From the attacks per colour (minors, rooks, queens). Field by field: a copy in one piece would wait for the stores.
#[inline(always)]
fn fill_maps(b: &BoardBB, hit: [[u64; 3]; 2], maps: &mut Maps) {
    let (w, l) = (b.pieces[0][0], b.pieces[1][0]);
    let pawns = [(w << 7) & NOT_H | (w << 9) & NOT_A, (l >> 9) & NOT_H | (l >> 7) & NOT_A];
    for c in 0..2 {
        let king = if b.pieces[c][5] == 0 { 0 } else { king_attacks(b.pieces[c][5].trailing_zeros() as usize) };
        let minor = pawns[c] | hit[c][0];
        let rook = minor | hit[c][1];
        let m = &mut maps[c];
        (m.pawn, m.minor, m.rook, m.all) = (pawns[c], minor, rook, rook | hit[c][2] | king);
    }
}

/// The relations of `old` that `new` lacks and the reverse, into `l`. A relation whose victim or attacker was replaced
/// by another piece is in both.
#[inline(always)]
fn differences(rows: &Rows, b: &BoardBB, old: &Seen, new: &Seen, flip: [usize; 2], l: &mut Lists) {
    #[cfg(target_arch = "x86_64")]
    if fast::enabled() {
        // SAFETY: the CPU features were checked.
        unsafe { fast::differences(old, new, flip, l) };
        return l.listed(rows);
    }
    differences_plain(b, old, new, flip, l);
    l.listed(rows);
}

/// The squares whose piece changed.
#[inline(always)]
fn changed(old: &Seen, new: &Seen) -> u64 {
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build.
    let m = unsafe {
        use std::arch::x86_64::*;
        let half = |i: usize| {
            let p = |s: &Codes| _mm256_loadu_si256((s.as_ptr() as *const __m256i).add(i));
            _mm256_movemask_epi8(_mm256_cmpeq_epi8(p(&old.codes), p(&new.codes))) as u32 as u64
        };
        !(half(0) | half(1) << 32)
    };
    #[cfg(not(target_feature = "avx2"))]
    let m = (0..64).fold(0, |m, s| m | ((old.codes[s] != new.codes[s]) as u64) << s);
    // The byte of an empty square means nothing.
    m & (old.occ & new.occ) | (old.occ ^ new.occ)
}

fn differences_plain(b: &BoardBB, old: &Seen, new: &Seen, flip: [usize; 2], l: &mut Lists) {
    let at = changed(old, new);
    // What went and what came, by attacker. Branches on whether something did are hard to predict: appended always,
    // counted if so.
    let (mut gone, mut came) = (Changes::new(), Changes::new());
    let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
    // Knights and sliders of the new board: their sets are compared.
    let mut x = both(1) | both(2) | both(3) | both(4);
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let is = new.att[s] & new.victims;
        let was = old.att[s] & old.victims & (at >> s & 1).wrapping_sub(1);
        let stays = was & is & !at;
        gone.add(s, was ^ stays);
        came.add(s, is ^ stays);
    }
    let mut near = 0;
    let mut y = at;
    while y != 0 {
        let v = y.trailing_zeros() as usize;
        y &= y - 1;
        near |= pawn_attackers(0, v) & b.pieces[0][0] | pawn_attackers(1, v) & b.pieces[1][0] | king_attacks(v) & both(5);
        // What stood here is gone, with all its relations; what came here has new ones, those of knights and sliders
        // listed above.
        let on = |s: &Seen| s.victims & (s.occ >> v & 1).wrapping_neg();
        let (was, is) = (old.codes[v] as usize & 15, new.codes[v] as usize & 15);
        gone.add(v, (STEPS[was][v] | old.att[v] & FAR[was]) & on(old));
        came.add(v, STEPS[is][v] & on(new));
    }
    // Pawns and kings that stand still and attack a changed square.
    near &= !at;
    while near != 0 {
        let s = near.trailing_zeros() as usize;
        near &= near - 1;
        let set = at & STEPS[new.codes[s] as usize & 15][s];
        gone.add(s, set & old.victims);
        came.add(s, set & new.victims);
    }
    let mut pairs = [const { std::mem::MaybeUninit::uninit() }; 2 * LIST];
    let g = gone.pairs(&mut pairs, 0);
    let n = came.pairs(&mut pairs, g);
    assert!(n <= 2 * LIST);
    (l.gone, l.n) = (g, n);
    for p in 0..2 {
        for (i, pair) in pairs[..n].iter().enumerate() {
            // SAFETY: the first `n` were written; both lists have as many entries.
            let (a, v) = unsafe { pair.assume_init() };
            let codes = if i < g { &old.codes } else { &new.codes };
            let row = file_row(codes[a as usize] as usize ^ 8 * p, a as usize ^ flip[p], codes[v as usize] as usize ^ 8 * p, v as usize ^ flip[p]);
            unsafe { *l.row[p].get_unchecked_mut(i) = (row * COLS) as u32 };
        }
    }
}

/// Attack sets of pawns and kings by code and square, none for the others.
static STEPS: [[u64; 64]; 16] = {
    let mut t = [[0; 64]; 16];
    let mut s = 0;
    while s < 64 {
        // `reach` has no pawns on the first and last rank.
        t[0][s] = reach(0, s);
        t[8][s] = reach(6, s);
        (t[5][s], t[13][s]) = (reach(5, s), reach(5, s));
        s += 1;
    }
    t
};
/// All ones for knights and sliders, by code.
const FAR: [u64; 16] = {
    let mut t = [0; 16];
    let mut i = 0;
    while i < 16 {
        if matches!(i % 8, 1..=4) {
            t[i] = !0;
        }
        i += 1;
    }
    t
};

/// Attackers and the victims they lost or gained.
struct Changes {
    of: [std::mem::MaybeUninit<(u64, usize)>; 200],
    n: usize,
}

impl Changes {
    #[inline(always)]
    fn new() -> Self {
        Changes { of: [const { std::mem::MaybeUninit::uninit() }; 200], n: 0 }
    }

    #[inline(always)]
    fn add(&mut self, s: usize, set: u64) {
        self.of[self.n].write((set, s));
        self.n += (set != 0) as usize;
    }

    /// Writes the pairs of squares (attacker, victim) from entry `i` on; returns the entry behind them.
    #[inline(always)]
    fn pairs(&mut self, to: &mut [std::mem::MaybeUninit<(u8, u8)>; 2 * LIST], mut i: usize) -> usize {
        // SAFETY: the first `n` entries were written, and entry `n` is written here. A set in them is not empty, and has at
        // most 8 squares; at most 64 attackers are listed.
        unsafe {
            self.of[self.n].write((0, 0));
            debug_assert!(self.n <= 64);
            let (mut e, mut left) = (0, self.of[0].assume_init().0);
            while left != 0 {
                to.get_unchecked_mut(i).write((self.of.get_unchecked(e).assume_init().1 as u8, left.trailing_zeros() as u8));
                i += 1;
                left &= left - 1;
                // On to the next attacker, without a branch.
                e += (left == 0) as usize;
                let next = self.of.get_unchecked(e).assume_init().0;
                left |= next & ((left == 0) as u64).wrapping_neg();
            }
        }
        i
    }
}

#[cfg(target_arch = "x86_64")]
mod fast {
    use super::*;
    use std::arch::x86_64::*;

    /// Ice Lake, Zen 4 and later. `RUSTDUCK_NO_AVX512` turns it off with the other AVX-512 kernels.
    #[inline(always)]
    pub(super) fn enabled() -> bool {
        static HAVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *HAVE.get_or_init(|| {
            crate::nnue::avx512::enabled()
                && is_x86_feature_detected!("avx512bw")
                && is_x86_feature_detected!("avx512vl")
                && is_x86_feature_detected!("avx512vbmi")
                && is_x86_feature_detected!("avx512vbmi2")
                && is_x86_feature_detected!("gfni")
                && is_x86_feature_detected!("bmi2")
                && is_x86_feature_detected!("popcnt")
                && crate::env_var("REL_PLAIN").is_err()
        })
    }

    #[repr(C, align(64))]
    struct A<T>(T);
    static SQ: A<[u8; 64]> = {
        let mut t = [0; 64];
        let mut i = 0;
        while i < 64 {
            t[i] = i as u8;
            i += 1;
        }
        A(t)
    };
    /// Gathers byte `r` of all eight boards in quadword `r`, last board first, as the bit matrix product wants them.
    static TURN: A<[u8; 64]> = {
        let mut t = [0; 64];
        let mut i = 0;
        while i < 64 {
            t[i] = ((7 - i % 8) * 8 + i / 8) as u8;
            i += 1;
        }
        A(t)
    };
    /// Reverses the bytes of each quadword (the ranks of a board).
    static RANKS: A<[u8; 64]> = {
        let mut t = [0; 64];
        let mut i = 0;
        while i < 64 {
            t[i] = (i % 16 ^ 7) as u8;
            i += 1;
        }
        A(t)
    };
    /// The diagonal with `rank - file` = index mod 16, and the antidiagonal with `rank + file` = index.
    static DIAG: A<[[u64; 16]; 2]> = {
        let mut t = [[0; 16]; 2];
        let mut s = 0;
        while s < 64 {
            let (f, r) = (s % 8, s / 8);
            t[0][(16 + r - f) % 16] |= 1 << s;
            t[1][r + f] |= 1 << s;
            s += 1;
        }
        A(t)
    };
    /// Attack sets by square: white pawns, black pawns, kings.
    static STEPS: A<[[u64; 64]; 3]> = {
        let mut t = [[0; 64]; 3];
        let mut s = 0;
        while s < 64 {
            t[0][s] = (1u64 << s << 7) & NOT_H | (1u64 << s << 8 << 1) & NOT_A;
            t[1][s] = (1u64 << s >> 8 >> 1) & NOT_H | (1u64 << s >> 7) & NOT_A;
            t[2][s] = reach(5, s);
            s += 1;
        }
        A(t)
    };

    /// `super::codes` with one store: 64 bytes are read back at once.
    #[target_feature(enable = "avx512f,avx512bw,avx512vbmi")]
    #[inline]
    pub(super) unsafe fn codes(squares: &[Option<Piece>; 64], out: &mut Codes) {
        // SAFETY: the features are enabled; a square is two bytes.
        unsafe {
            let k = _mm512_set1_epi16(i16::from_le_bytes([8, 1]));
            let half = |i: usize| _mm512_maddubs_epi16(_mm512_loadu_si512((squares.as_ptr() as *const __m512i).add(i)), k);
            let even = _mm512_add_epi8(_mm512_load_si512(SQ.0.as_ptr() as *const __m512i), _mm512_load_si512(SQ.0.as_ptr() as *const __m512i));
            _mm512_storeu_si512(out.as_mut_ptr() as *mut __m512i, _mm512_permutex2var_epi8(half(0), even, half(1)));
        }
    }

    /// `attack_sets_plain`, eight pieces at a time, and the sets of all other pieces.
    #[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512vbmi,avx512vbmi2,gfni,bmi1,bmi2,popcnt,lzcnt")]
    pub(super) unsafe fn attack_sets(b: &BoardBB, new: &mut Seen, maps: &mut Maps) {
        let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
        let (knights, bishops, rooks, queens) = (both(1), both(2), both(3), both(4));
        let all = knights | bishops | rooks | queens;
        let n = all.count_ones();
        // SAFETY: the features are enabled; the tables are 64-byte aligned.
        unsafe {
            let load = |p: *const u8| _mm512_load_si512(p as *const __m512i);
            let steps = STEPS.0.as_ptr() as *const u8;
            // In registers all the way: loads that straddle two fresh stores would wait for both to leave the store queue.
            let mut sets = [_mm512_setzero_si512(); 2];
            let slow = n > 16;
            if slow {
                crate::cold_path();
                attack_sets_plain(b, new, maps);
            } else {
                let occ = new.occ;
                // Bit i: about the i-th of these pieces in square order.
                let of = |m: u64| _pext_u64(m, all) as u32;
                let (kn, kd, ko) = (of(knights), of(bishops | queens), of(rooks | queens));
                let (kl, kq) = (of(b.occ[1]), of(queens));
                let mut hit = [[0u64; 3]; 2];
                let squares = _mm512_castsi512_si128(_mm512_maskz_compress_epi8(all, load(SQ.0.as_ptr())));
                let ranks = load(RANKS.0.as_ptr());
                let set = |x: u64| _mm512_set1_epi64(x as i64);
                // Mirrors every rank: bit i of each byte to bit 7 - i.
                let mirror = |v| _mm512_gf2p8affine_epi64_epi8::<0>(v, _mm512_set1_epi64(0x8040_2010_0804_0201u64 as i64));
                let mut batch = |sq8: __m128i, at: u32| -> __m512i {
                    let (kn, kd, ko, kl) = ((kn >> at) as u8, (kd >> at) as u8, (ko >> at) as u8, (kl >> at) as u8);
                    let sq = _mm512_cvtepu8_epi64(sq8);
                    let (f, r) = (_mm512_and_si512(sq, set(7)), _mm512_srli_epi64::<3>(sq));
                    let bit = _mm512_sllv_epi64(set(1), sq);
                    let free = _mm512_andnot_si512(bit, set(occ));
                    // As `bitboard::along`: taking the piece's bit from the blockers changes the squares up to the first
                    // one; with the squares of the line in reverse order the same finds those below.
                    macro_rules! along {
                        ($line:expr, $rev:expr) => {{
                            let line = $line;
                            let x = _mm512_and_si512(free, line);
                            let up = _mm512_sub_epi64(x, bit);
                            let down = $rev(_mm512_sub_epi64($rev(x), $rev(bit)));
                            // (up ^ down) & line
                            _mm512_ternarylogic_epi64::<0b0010_1000>(up, down, line)
                        }};
                    }
                    let turn = |v| _mm512_shuffle_epi8(v, ranks);
                    let line = |t: &[u64; 16], i| {
                        let p = t.as_ptr() as *const u8;
                        _mm512_permutex2var_epi64(load(p), i, load(p.add(64)))
                    };
                    let a0 = along!(line(&DIAG.0[0], _mm512_sub_epi64(r, f)), turn);
                    let a1 = along!(line(&DIAG.0[1], _mm512_add_epi64(r, f)), turn);
                    let a2 = along!(_mm512_sllv_epi64(set(!NOT_A), f), turn);
                    let a3 = along!(_mm512_sllv_epi64(set(0xff), _mm512_andnot_si512(set(7), sq)), mirror);
                    // The knight's squares from c3, moved; the two or three files it cannot reach hold what wrapped.
                    let (from, jumps) = (set(18), set(0x0000_000A_1100_110A));
                    let near = _mm512_mask_blend_epi64(_mm512_test_epi64_mask(sq, set(4)), set(0x3F3F_3F3F_3F3F_3F3F), set(0xFCFC_FCFC_FCFC_FCFC));
                    let (up, down) = (_mm512_sllv_epi64(jumps, _mm512_sub_epi64(sq, from)), _mm512_srlv_epi64(jumps, _mm512_sub_epi64(from, sq)));
                    // (up | down) & near
                    let mut a = _mm512_maskz_ternarylogic_epi64::<0b1010_1000>(kn, up, down, near);
                    a = _mm512_mask_ternarylogic_epi64::<0b1111_1110>(a, kd, a0, a1);
                    a = _mm512_mask_ternarylogic_epi64::<0b1111_1110>(a, ko, a2, a3);
                    // Byte s: which of the eight attack square s. Then one test per colour and kind.
                    let who = _mm512_gf2p8affine_epi64_epi8::<0>(_mm512_set1_epi64(0x8040_2010_0804_0201u64 as i64), _mm512_permutexvar_epi8(load(TURN.0.as_ptr()), a));
                    let q = (kq >> at) as u8;
                    let on = |k: u8| _mm512_test_epi8_mask(who, _mm512_set1_epi8(k as i8));
                    for (h, m) in hit.iter_mut().zip([!kl, kl]) {
                        h[0] |= on((kn | kd & !q) & m);
                        h[1] |= on(ko & !q & m);
                        h[2] |= on(q & m);
                    }
                    a
                };
                sets[0] = batch(squares, 0);
                if n > 8 {
                    sets[1] = batch(_mm_srli_si128::<8>(squares), 8);
                }
                fill_maps(b, hit, maps);
            }
            // By square, a rank at a time.
            let (wp, bp, kings) = (b.pieces[0][0], b.pieces[1][0], both(5));
            let mut nth = _mm512_setr_epi64(0, 1, 2, 3, 4, 5, 6, 7);
            for r in 0..8 {
                let of = |m: u64| (m >> (8 * r)) as u8;
                let to = new.att.as_mut_ptr().add(8 * r);
                let v = if slow {
                    _mm512_loadu_si512(to as *const __m512i)
                } else {
                    let i = _mm512_maskz_expand_epi64(of(all), nth);
                    nth = _mm512_add_epi64(nth, _mm512_set1_epi64(of(all).count_ones() as i64));
                    _mm512_maskz_permutex2var_epi64(of(all), sets[0], i, sets[1])
                };
                let v = _mm512_mask_load_epi64(v, of(wp), steps.add(64 * r) as *const i64);
                let v = _mm512_mask_load_epi64(v, of(bp), steps.add(512 + 64 * r) as *const i64);
                let v = _mm512_mask_load_epi64(v, of(kings), steps.add(1024 + 64 * r) as *const i64);
                _mm512_storeu_si512(to as *mut __m512i, v);
            }
        }
    }

    /// Our own order of the rows: a row's number from sums and small tables. By code: the first pair of an attacker, the
    /// logarithm of the places for each square it can stand on, and which bits of the victim's direction and distance
    /// make up the place; bit 15 for the pieces that make single steps (`STEP`), the others have `slide`.
    const FIRST: A<[u16; 32]> = A({
        let mut t = [0; 32];
        let (mut i, mut n) = (0, 0);
        while i < 16 {
            t[i] = n;
            if i % 8 < 6 {
                n += 64 << LOG.0[i];
            }
            i += 1;
        }
        t
    });
    const LOG: A<[u16; 32]> = A([1, 3, 4, 4, 5, 3, 0, 0, 1, 3, 4, 4, 5, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    const BITS: A<[u16; 32]> = A({
        let mut t = [0; 32];
        let mut i = 0;
        while i < 16 {
            t[i] = (1 << LOG.0[i]) - 1 | if matches!(i % 8, 0 | 1 | 5) { 1 << 15 } else { 0 };
            i += 1;
        }
        t
    });
    const VICTIMS: A<[u16; 32]> = A({
        let mut t = [0; 32];
        let mut i = 0;
        while i < 16 {
            t[i] = VICTIM[i] as u16;
            i += 1;
        }
        t
    });
    /// By `ranks up & 7 | files right & 7`, 3 bits each: a number below 8, different for all steps of a king and for all
    /// of a knight; odd for those of a pawn to the right.
    const STEP: A<[u8; 64]> = A({
        let steps: [[(usize, usize); 8]; 2] = [
            [(7, 1), (1, 1), (7, 7), (1, 7), (7, 0), (1, 0), (0, 1), (0, 7)],
            [(1, 2), (2, 1), (7, 2), (6, 1), (1, 6), (2, 7), (7, 6), (6, 7)],
        ];
        let mut t = [0; 64];
        let mut i = 0;
        while i < 16 {
            let (f, r) = steps[i / 8][i % 8];
            t[r * 8 + f] = (i % 8) as u8;
            i += 1;
        }
        t
    });

    /// What `numbers` works out for one relation and one perspective.
    pub(super) fn row(code: usize, a: usize, victim: usize, v: usize) -> usize {
        let (df, dr) = ((v % 8).wrapping_sub(a % 8), (v / 8).wrapping_sub(a / 8));
        let place = if BITS.0[code] >> 15 != 0 {
            STEP.0[(dr & 7) * 8 | df & 7] as usize
        } else if dr == 0 {
            v % 8
        } else {
            v / 8 + if df == 0 { 8 } else if df == dr { 16 } else { 24 }
        };
        (FIRST.0[code] as usize + (a << LOG.0[code]) + (place & (BITS.0[code] & 31) as usize)) * 10 + VICTIM[victim] as usize
    }

    /// The rows of `n` relations of attackers on the squares `a` with victims on `v` (their first 64), the first `gone` of
    /// them on the old board; to entry `to` on of the lists.
    #[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512vbmi,bmi1,bmi2,popcnt,lzcnt")]
    #[inline]
    #[allow(clippy::too_many_arguments)]
    unsafe fn numbers(a: __m512i, v: __m512i, n: usize, gone: usize, old: &Codes, new: &Codes, flip: [usize; 2], l: &mut Lists, to: usize) {
        assert!(n <= 64 && to + n <= 2 * LIST);
        let halves = [(_mm512_castsi512_si256(a), _mm512_castsi512_si256(v)), (_mm512_extracti64x4_epi64::<1>(a), _mm512_extracti64x4_epi64::<1>(v))];
        // SAFETY: the features are enabled; the lists have room for `n` entries rounded up to 32.
        unsafe {
            const LOW: u64 = 0x5555_5555_5555_5555;
            let load = |p: *const u8| _mm512_loadu_si512(p as *const __m512i);
            let word = |t: &A<[u16; 32]>, i| _mm512_permutexvar_epi16(i, _mm512_load_si512(t.0.as_ptr() as *const __m512i));
            let set = |x: u16| _mm512_set1_epi16(x as i16);
            let (old, new) = (load(old.as_ptr()), load(new.as_ptr()));
            for (i, (a, v)) in halves.into_iter().enumerate() {
                let i = 32 * i;
                if i >= n {
                    break;
                }
                let (a, v) = (_mm512_cvtepu8_epi16(a), _mm512_cvtepu8_epi16(v));
                let was = _bzhi_u64(LOW, 2 * gone.saturating_sub(i).min(32) as u32);
                let code = |s| _mm512_mask_permutexvar_epi8(_mm512_maskz_permutexvar_epi8(LOW, s, new), was, s, old);
                let (attacker, victim) = (code(a), code(v));
                for p in 0..2 {
                    let turn = |s| _mm512_xor_si512(s, set(flip[p] as u16));
                    let (a, v) = (turn(a), turn(v));
                    let seen = |c| _mm512_xor_si512(c, set(8 * p as u16));
                    let (attacker, victim) = (seen(attacker), seen(victim));
                    let file = |s| _mm512_and_si512(s, set(7));
                    let (vf, vr) = (file(v), _mm512_srli_epi16::<3>(v));
                    let (df, dr) = (_mm512_sub_epi16(vf, file(a)), _mm512_sub_epi16(vr, _mm512_srli_epi16::<3>(a)));
                    let step = _mm512_or_si512(_mm512_slli_epi16::<3>(file(dr)), file(df));
                    let step = _mm512_maskz_permutexvar_epi8(LOW, step, _mm512_load_si512(STEP.0.as_ptr() as *const __m512i));
                    let place = _mm512_mask_mov_epi16(set(24), _mm512_cmpeq_epi16_mask(df, dr), set(16));
                    let place = _mm512_mask_mov_epi16(place, _mm512_testn_epi16_mask(df, df), set(8));
                    let place = _mm512_mask_mov_epi16(_mm512_or_si512(place, vr), _mm512_testn_epi16_mask(dr, dr), vf);
                    let bits = word(&BITS, attacker);
                    let place = _mm512_and_si512(_mm512_mask_mov_epi16(place, _mm512_movepi16_mask(bits), step), bits);
                    let pair = _mm512_add_epi16(_mm512_add_epi16(word(&FIRST, attacker), _mm512_sllv_epi16(a, word(&LOG, attacker))), place);
                    let victim = word(&VICTIMS, victim);
                    for (h, (pair, victim)) in [
                        (_mm512_castsi512_si256(pair), _mm512_castsi512_si256(victim)),
                        (_mm512_extracti64x4_epi64::<1>(pair), _mm512_extracti64x4_epi64::<1>(victim)),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        // pair * 10 + victim.
                        let both = _mm512_or_si512(_mm512_cvtepu16_epi32(pair), _mm512_slli_epi32::<16>(_mm512_cvtepu16_epi32(victim)));
                        let row = _mm512_madd_epi16(both, _mm512_set1_epi32(1 << 16 | 10));
                        let at = l.row[p].as_mut_ptr().add(to + i + 16 * h);
                        _mm512_storeu_si512(at as *mut __m512i, _mm512_slli_epi32::<{ COLS.trailing_zeros() }>(row));
                    }
                }
            }
        }
    }

    /// `differences_plain` on the sets of all pieces, a rank at a time.
    #[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512vbmi,avx512vbmi2,bmi1,bmi2,popcnt,lzcnt")]
    pub(super) unsafe fn differences(old: &Seen, new: &Seen, flip: [usize; 2], l: &mut Lists) {
        // SAFETY: the features are enabled; all loads are of whole arrays' eighths.
        unsafe {
            let at = changed(old, new);
            let still = old.occ & !at;
            let (vo, vn, moved) = (_mm512_set1_epi64(old.victims as i64), _mm512_set1_epi64(new.victims as i64), _mm512_set1_epi64(at as i64));
            let mut sets = std::mem::MaybeUninit::<A<[[u64; 64]; 2]>>::uninit();
            let sets = &mut *sets.as_mut_ptr();
            let mut any = [0u64; 2];
            for r in 0..8 {
                let of = |m: u64| (m >> (8 * r)) as u8;
                let get = |p: &Seen| _mm512_loadu_si512(p.att.as_ptr().add(8 * r) as *const __m512i);
                let was = _mm512_maskz_and_epi64(of(old.occ), get(old), vo);
                let is = _mm512_maskz_and_epi64(of(new.occ), get(new), vn);
                // was & is & !moved, for pieces that stand still.
                let stays = _mm512_maskz_ternarylogic_epi64::<0b0100_0000>(of(still), was, is, moved);
                for (k, v) in [was, is].into_iter().enumerate() {
                    let v = _mm512_andnot_si512(stays, v);
                    _mm512_store_si512(sets.0[k].as_mut_ptr().add(8 * r) as *mut __m512i, v);
                    // Turned, not shifted into place: the compiler would collect eight masks in a vector.
                    any[k] = (any[k] | _mm512_test_epi64_mask(v, v) as u64).rotate_right(8);
                }
            }
            // The pairs of squares, those of the old board first, put together in registers (see `attack_sets`).
            let squares = _mm512_load_si512(SQ.0.as_ptr() as *const __m512i);
            let zero = _mm512_setzero_si512();
            let (mut a, mut v) = (zero, zero);
            // Of those: listed already, how many since, and how many of these are gone.
            let (mut to, mut n, mut gone) = (0, 0, 0);
            l.gone = 0;
            for k in 0..2 {
                let mut x = any[k];
                while x != 0 {
                    let s = x.trailing_zeros() as usize;
                    x &= x - 1;
                    let set = sets.0[k][s];
                    // At most eight: a piece attacks no more occupied squares.
                    let m = set.count_ones() as usize;
                    if n + m > 64 {
                        crate::cold_path();
                        numbers(a, v, n, if k == 0 { n } else { gone }, &old.codes, &new.codes, flip, l, to);
                        (to, n, gone) = (to + n, 0, 0);
                    }
                    let places = _bzhi_u64(!0, m as u32) << n;
                    v = _mm512_mask_expand_epi8(v, places, _mm512_maskz_compress_epi8(set, squares));
                    a = _mm512_mask_mov_epi8(a, places, _mm512_set1_epi8(s as i8));
                    n += m;
                }
                if k == 0 {
                    gone = n;
                    l.gone = to + n;
                }
            }
            numbers(a, v, n, gone, &old.codes, &new.codes, flip, l, to);
            l.n = to + n;
        }
    }
}

#[cfg(test)]
/// Both perspectives' sums of a board, from nothing and from the definition of the rows.
pub(crate) fn from_scratch(rows: &Rows, b: &crate::Board) -> [Extra; 2] {
    let at = |s: usize| b.squares[s].map(|p| (p.color as usize, p.kind as usize));
    let mut out = [Extra::ZERO; 2];
    for (p, out) in out.iter_mut().enumerate() {
        let king = b.bb.pieces[p][5].trailing_zeros() as usize;
        let flip = if p == 1 { 56 } else { 0 } ^ if king & 7 >= 4 { 7 } else { 0 };
        for a in 0..64 {
            let Some((c, k)) = at(a) else { continue };
            // By walking.
            let (steps, far): (&[(i32, i32)], bool) = match k {
                0 => (if c == 0 { &[(-1, 1), (1, 1)] } else { &[(-1, -1), (1, -1)] }, false),
                1 => (&[(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)], false),
                2 => (&[(1, 1), (1, -1), (-1, 1), (-1, -1)], true),
                3 => (&[(1, 0), (0, 1), (-1, 0), (0, -1)], true),
                _ => (&[(1, 1), (1, -1), (-1, 1), (-1, -1), (1, 0), (0, 1), (-1, 0), (0, -1)], k == 4),
            };
            for (df, dr) in steps {
                let (mut f, mut r) = ((a % 8) as i32, (a / 8) as i32);
                loop {
                    (f, r) = (f + df, r + dr);
                    if !(0..8).contains(&f) || !(0..8).contains(&r) {
                        break;
                    }
                    let v = (8 * r + f) as usize;
                    if let Some((cv, kv)) = at(v) {
                        if kv != 5 {
                            let own = |c: usize, k: usize| (c != p) as usize * 8 + k;
                            let row = row(own(c, k), a ^ flip, own(cv, kv), v ^ flip);
                            let src = *out;
                            let mut l = Lists::new();
                            (l.row[0][0], l.n) = ((row * COLS) as u32, 1);
                            l.listed(rows);
                            let small = if !LARGE || rows.no_large { &l.row[0][..1] } else { &l.small[0][..l.n_small[0]] };
                            let one = Found { subs: &[], adds: small, wide: &l.wide[0][..l.n_wide[0]] };
                            // SAFETY: two valid sums.
                            unsafe { sum_plain(rows.w.as_ptr() as *const u8, rows.wide.as_ptr() as *const u8, &src, out, one) };
                        }
                        break;
                    }
                    if !far {
                        break;
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod walk {
    use crate::nnue::{Active, Network, NnueState};
    use crate::Board;
    use std::sync::Arc;

    /// Random walks that evaluate at random plies (so by updates over several plies), with undos: `FEN | cp` lines to RUSTDUCK_DUMP_OUT.
    #[test]
    #[ignore]
    fn rel_walk_dump() {
        let net = Arc::new(Network::embedded());
        let mut seed = 77u64;
        let mut out = String::new();
        let mut starts: Vec<String> = crate::uci::BENCH_FENS.iter().map(|s| s.to_string()).collect();
        for f in ["4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 w - - 0 1", "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 b - - 0 1", "4k3/8/8/8/8/8/8/4K3 w - - 0 1", "8/2k5/8/8/3K4/8/8/8 b - - 0 1",
            "k7/8/8/3pP3/8/8/8/7K w - d6 0 1", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ w - - 0 1", "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ b - - 0 1",
            "rnbqkb1r/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3", "4k3/P7/8/8/8/8/p7/4K3 w - - 0 1", "nnnnk3/nnnn4/8/8/8/8/4NNNN/3KNNNN w - - 0 1", "k1rrrrrr/1rrr4/8/8/8/8/4RRR1/RRRRRR1K w - - 0 1",
            "r3k2r/pppqbppp/2npbn2/4p3/4P3/2NPBN2/PPPQBPPP/R3K2R w KQkq - 0 1", "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1", "3k4/8/2pp4/8/3K4/8/4PP2/8 w - - 0 1"] {
            starts.push(f.into());
        }
        let mut moves = Vec::new();
        let (mut n, mut checks, mut kinds) = (0, 0, [0u32; 4]);
        for fen in &starts {
            for _ in 0..12 {
                let mut board = Board::new();
                board.set_fen(fen);
                board.nnue = Some(NnueState::<Active>::new(net.clone(), &board).into());
                let mut undo: Vec<(crate::Move, _)> = Vec::new();
                for ply in 0..160 {
                    if ply == 0 || crate::tt::splitmix64(&mut seed) % 3 == 0 {
                        let e = board.nnue.as_ref().unwrap().evaluate_board(&board);
                        out += &format!("{} | {e}\n", crate::tune::board_to_fen(&board));
                        n += 1;
                        assert_eq!(e, NnueState::<Active>::new(net.clone(), &board).evaluate_board(&board));
                        let (all, side) = (net.refresh_with_relations(&board), board.side_to_move);
                        assert_eq!(e, crate::nnue::evaluate_acc(&net, &all, side, board.bb.occ_all().count_ones()));
                        checks += board.is_in_check(board.side_to_move) as u32;
                    }
                    if !undo.is_empty() && crate::tt::splitmix64(&mut seed) % 7 == 0 {
                        let (m, u) = undo.pop().unwrap();
                        board.undo_move(m, u);
                        continue;
                    }
                    board.generate_legal_moves(false, &mut moves);
                    if moves.is_empty() {
                        break;
                    }
                    let mv = moves[(crate::tt::splitmix64(&mut seed) % moves.len() as u64) as usize];
                    kinds[0] += mv.promotion().is_some() as u32;
                    kinds[1] += mv.is_en_passant() as u32;
                    kinds[2] += mv.is_castle() as u32;
                    kinds[3] += (board.squares[mv.from() as usize].unwrap().kind == crate::PieceType::King && (mv.from() & 7 >= 4) != (mv.to() & 7 >= 4)) as u32;
                    let u = board.make_move(mv);
                    undo.push((mv, u));
                }
            }
        }
        eprintln!("walk: {n} positions, {checks} in check; moves: {} promotions, {} en passant, {} castling, {} kings across the middle", kinds[0], kinds[1], kinds[2], kinds[3]);
        std::fs::write(crate::env_var("DUMP_OUT").unwrap(), out).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tt::splitmix64;
    use crate::Board;

    /// Rows of random values, `large` of them beyond a byte.
    fn random_rows(large: u64) -> Rows {
        let mut x = 5u64;
        let mut b = Vec::with_capacity(BYTES);
        for _ in 0..ROWS {
            let wide = splitmix64(&mut x) % 100 < large;
            for _ in 0..COLS {
                let r = splitmix64(&mut x);
                let v = if wide && r % 40 == 0 { (r >> 32) as i16 % 512 } else { (r >> 32) as i8 as i16 };
                b.extend(v.to_le_bytes());
            }
        }
        Rows::from_bytes(&b, |q| q).unwrap()
    }

    #[test]
    fn every_relation_has_its_own_row() {
        let mut seen = std::collections::HashSet::new();
        for (code, from) in FROM.iter().enumerate() {
            for (a, f) in from.iter().enumerate() {
                for v in (0..64).filter(|v| f.reach >> v & 1 == 1) {
                    for victim in [0, 1, 2, 3, 4, 8, 9, 10, 11, 12] {
                        assert!(seen.insert(row(code, a, victim, v)), "{code} {a} {victim} {v}");
                    }
                }
            }
        }
        assert_eq!(seen.len(), ROWS);
    }

    /// Updates from anywhere to anywhere give the sums of the definition: random boards (up to 64 pieces, any number of
    /// queens, pawns on the last ranks left out) and walks that jump between plies.
    #[test]
    fn updates_match_the_definition() {
        for large in if LARGE { &[0, 20][..] } else { &[0] } {
            let large = *large;
            let rows = random_rows(large);
            assert_eq!(rows.no_large, large == 0);
            let mut state = State::new(true);
            let mut x = 11u64;
            let mut known = vec![None; 40];
            let mut b = Board::new();
            for i in 0..3000 {
                let mut rnd = |n: u64| splitmix64(&mut x) % n;
                if i % 7 == 0 {
                    b = Board::new();
                    let most = [8, 20, 31, 62][rnd(4) as usize];
                    for (color, _) in [(crate::Color::White, 0), (crate::Color::Black, 0)] {
                        while !b.squares.contains(&Some(Piece { color, kind: crate::PieceType::King })) {
                            let s = rnd(64) as usize;
                            if b.squares[s].is_none() {
                                b.squares[s] = Some(Piece { color, kind: crate::PieceType::King });
                            }
                        }
                    }
                    for _ in 0..most {
                        change(&mut b, &mut rnd);
                    }
                }
                for _ in 0..rnd(5) {
                    change(&mut b, &mut rnd);
                }
                b.bb = BoardBB::default();
                for s in 0..64 {
                    if let Some(p) = b.squares[s] {
                        b.bb.pieces[p.color as usize][p.kind as usize] |= 1 << s;
                        b.bb.occ[p.color as usize] |= 1 << s;
                    }
                }
                let top = rnd(38) as usize;
                known[top + 1..].fill(None);
                let below = (0..top).rev().find_map(|k| known[k]);
                let mirror = [0, 1].map(|p| b.bb.pieces[p][5].trailing_zeros() & 7 >= 4);
                let mut maps = NO_MAPS;
                state.update(&rows, &b.bb, &b.squares, top, below, mirror, &mut maps);
                known[top] = Some(top);
                let want = from_scratch(&rows, &b);
                for p in 0..2 {
                    assert!(state.sums(top)[p].0 == want[p].0, "position {i}, side {p}");
                }
                for (m, c) in maps.iter().zip([crate::Color::White, crate::Color::Black]) {
                    assert_eq!(*m, crate::movegen::threat_maps(&b, c));
                }
            }
        }
    }

    /// Puts something else on a random square, but leaves the kings.
    fn change(b: &mut Board, rnd: &mut impl FnMut(u64) -> u64) {
        use crate::PieceType::*;
        let s = rnd(64) as usize;
        if b.squares[s].is_some_and(|p| p.kind == King) {
            return;
        }
        let kind = [Pawn, Knight, Bishop, Rook, Queen, Queen][rnd(6) as usize];
        let color = [crate::Color::White, crate::Color::Black][rnd(2) as usize];
        b.squares[s] = (rnd(8) > 0 && (kind != Pawn || (8..56).contains(&s))).then_some(Piece { color, kind });
    }
}
