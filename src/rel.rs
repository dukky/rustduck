//! Relation inputs (nets trained with `--rel full --rel-width N --rel-clip 127`, docs/net-inputs-1226.md on branch
//! net-inputs-1226): one feature per pair of pieces (A, V) where A's plain attack set (current occupancy, no x-rays, no
//! pins) holds V's square, by both colours, kinds and squares; V is no king. The rows go to the first `COLS / 2` neurons
//! of both halves of the accumulator, so into whole pair products. Squares and colours are seen from each perspective,
//! mirrored with its king; the king buckets do not apply.
//!
//! Their sums are kept apart from the accumulators (`Extra`) and added on the way to the activation: a change of king
//! bucket, which rebuilds an accumulator, leaves them alone. A position evaluated starts from the sums of the most
//! similar one of a few evaluated lately (`State::update`), above or below it or beside it in the tree, finds the
//! relations that went and came by comparing attack sets, square by square, and adds and subtracts their rows. If a
//! king is on the other half of the board there, its side starts instead from the last position that side rebuilt with
//! its king on this half (`State::entries`).
//!
//! The rows have a file of their own, `net/rel.bin` (empty for a net without relations; `scripts/net_pack.py` writes
//! it), all integers little-endian:
//!
//! - `RDRL`, a version byte (1), a zero byte, the columns as u16 (256 or 512), the rows as u32 (`ROWS`), and the
//!   Adler-32 of its `nnue.bin` followed by the row bytes as u32: so no other net's rows are taken;
//! - `ROWS` rows of `COLS` signed bytes, -127 to 127, in the trainer's order.
//!
//! The joined form, `nnue.bin` directly followed by `rel.bin`, is what `EvalFile` and the Makefile's `EVALFILE=` take.
//! The embedded net decides about the build: without rows (`ON`) all of this compiles away, with rows their width is
//! `COLS`.

use crate::bitboard::{king_attacks, knight_attacks, pawn_attackers, BoardBB};
#[cfg(not(target_feature = "avx2"))]
use crate::bitboard::{bishop_attacks, rook_attacks};
use crate::hugemem::HugeBuf;
use crate::movegen::ThreatMaps;
use crate::nnue::head::lane;
use crate::nnue::H;
use crate::Piece;

/// The embedded net's rows: `net/rel.bin`, or what follows the net in a joined `net/nnue.bin`; empty for none.
pub(crate) const EMBEDDED: &[u8] = {
    let own = include_bytes!("../net/rel.bin");
    match crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).1 {
        Some(tail) => {
            assert!(own.is_empty(), "net/nnue.bin holds relation rows and net/rel.bin is not empty");
            tail
        }
        None => own,
    }
};
/// Whether this build knows relations (tests always do).
pub(crate) const ON: bool = !EMBEDDED.is_empty() || cfg!(test);
/// The trainer's `--rel-width`: the embedded rows'.
pub(crate) const COLS: usize = if EMBEDDED.is_empty() { 512 } else { EMBEDDED[6] as usize | (EMBEDDED[7] as usize) << 8 };
/// Lanes of the accumulator from the first on that the relations add to (x86; `Extra::at` for others).
pub(crate) const LANES: usize = if ON { COLS } else { 0 };
const _: () = assert!(EMBEDDED.is_empty() || crate::nnue::HEAD && is_rows(EMBEDDED) && EMBEDDED.len() == HEADER + ROWS * COLS, "net/rel.bin: not relation rows, or cut short");
const _: () = assert!((COLS == 256 || COLS == 512) && COLS <= H, "net/rel.bin: 256 or 512 columns");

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
const MAGIC: [u8; 4] = *b"RDRL";
const HEADER: usize = 16;

/// Whether these bytes start as a file of rows does.
pub(crate) const fn is_rows(b: &[u8]) -> bool {
    b.len() >= HEADER && b[0] == MAGIC[0] && b[1] == MAGIC[1] && b[2] == MAGIC[2] && b[3] == MAGIC[3]
}

/// Adler-32 (RFC 1950) of the parts one after the other.
fn adler32(parts: [&[u8]; 2]) -> u32 {
    const M: u32 = 65521;
    let (mut a, mut b) = (1u32, 0u32);
    for part in parts {
        // Blocks of 32 bytes, in 32 sums each, which compilers turn into vectors; the remainders are taken after 4 KB.
        let mut big = part.chunks_exact(4096);
        for block in &mut big {
            let (mut sum, mut before) = ([0u32; 32], [0u32; 32]);
            for x in block.chunks_exact(32) {
                for i in 0..32 {
                    before[i] += sum[i];
                    sum[i] += x[i] as u32;
                }
            }
            let mut to_b = 0u64;
            for i in 0..32 {
                to_b += 32 * before[i] as u64 + (32 - i as u64) * sum[i] as u64;
            }
            b = ((b as u64 + 4096 * a as u64 + to_b) % M as u64) as u32;
            a = (a + sum.iter().sum::<u32>()) % M;
        }
        for &x in big.remainder() {
            a = (a + x as u32) % M;
            b = (b + a) % M;
        }
    }
    b << 16 | a
}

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
pub(crate) fn file_row(code: usize, a: usize, victim: usize, v: usize) -> usize {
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
        if !ON {
            None
        } else if cfg!(target_arch = "x86_64") {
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

/// The rows of an update, as the bytes of `Rows::w` they start at.
#[derive(Clone, Copy)]
struct Found<'a> {
    subs: &'a [u32],
    adds: &'a [u32],
}

#[derive(Clone)]
pub(crate) struct Rows {
    /// In the order of `row`.
    w: HugeBuf<Line>,
}

/// Whether the rows are in our own order (`fast::row`), whose numbers vector code works out; else in the file's.
#[cfg(target_arch = "x86_64")]
fn own_order() -> bool {
    cfg!(target_feature = "avx2") || fast::enabled()
}

/// Where a relation's row is in `Rows`.
fn row(code: usize, a: usize, victim: usize, v: usize) -> usize {
    #[cfg(target_arch = "x86_64")]
    if own_order() {
        return fast::row(code, a, victim, v);
    }
    file_row(code, a, victim, v)
}

impl Rows {
    /// From a file of rows, which must belong to `net`. `slot(q)`: the place of the file's pair `q` in the engine's order.
    pub(crate) fn from_bytes(b: &[u8], net: &[u8], slot: impl Fn(usize) -> usize) -> Result<Self, String> {
        let int = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
        if !is_rows(b) || b[4] != 1 || b[5] != 0 {
            return Err("relation rows: bad header".into());
        }
        let (cols, rows) = ((int(4) >> 16) as usize, int(8) as usize);
        if rows != ROWS || b.len() != HEADER + rows * cols {
            return Err(format!("relation rows: {} bytes with {rows} rows of {cols}, not {ROWS} rows", b.len()));
        }
        if !ON || cols != COLS {
            let has = if ON { format!("rows of {COLS}") } else { "no relation inputs".into() };
            return Err(format!("relation rows of {cols} columns, but this engine was built with {has}: build it with this net (make EVALFILE=...)"));
        }
        if adler32([net, &b[HEADER..]]) != int(12) {
            return Err("relation rows: the checksum is not that of this net and these rows".into());
        }
        let b = &b[HEADER..];
        // Where each byte of a row comes from.
        let mut from = [0usize; COLS];
        for j in 0..COLS {
            let q = slot(j % (COLS / 2));
            match Extra::at(lane(j / (COLS / 2) * (H / 2) + q)) {
                Some(c) => from[place(c)] = j,
                None => return Err("the neuron order takes a relation column out of its half's first".into()),
            }
        }
        #[cfg(target_arch = "x86_64")]
        let rows = if own_order() { fast::ROWS } else { ROWS };
        #[cfg(not(target_arch = "x86_64"))]
        let rows = ROWS;
        // SAFETY: all-zero is valid.
        let mut w = unsafe { crate::nnue::head::hot_table::<Line>(rows * COLS / 64) };
        // SAFETY: as many bytes were allocated.
        let bytes = unsafe { std::slice::from_raw_parts_mut(w.as_mut_ptr() as *mut u8, rows * COLS) };
        let mut least = 0i8;
        for (code, reaches) in FROM.iter().enumerate() {
            for (a, f) in reaches.iter().enumerate() {
                for v in (0..64).filter(|v| f.reach >> v & 1 == 1) {
                    for victim in [0, 1, 2, 3, 4, 8, 9, 10, 11, 12] {
                        let (r, file) = (row(code, a, victim, v), file_row(code, a, victim, v));
                        let to: &mut [u8; COLS] = (&mut bytes[r * COLS..][..COLS]).try_into().unwrap();
                        let src: &[u8; COLS] = b[file * COLS..][..COLS].try_into().unwrap();
                        for (p, (to, &j)) in to.iter_mut().zip(&from).enumerate() {
                            let x = src[j];
                            least = least.min(x as i8);
                            *to = x ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 };
                        }
                    }
                }
            }
        }
        if least == i8::MIN {
            return Err("relation rows: a value beyond -127 to 127".into());
        }
        Ok(Rows { w })
    }

    /// `dst = src - Σ subs + Σ adds` (wrapping).
    ///
    /// # Safety
    /// Both must be valid; they may be the same.
    #[inline(always)]
    unsafe fn sum(&self, src: *const Extra, dst: *mut Extra, l: Found) {
        let w = self.w.as_ptr() as *const u8;
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        // SAFETY: the rows are `COLS` bytes each (`Lists`), and the CPU features are checked or the build's.
        unsafe {
            if crate::nnue::head::kernels::pw512() != 0 {
                sum512(w, src, dst, l)
            } else {
                sum256(w, src, dst, l)
            }
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: the rows are `COLS` bytes each (`Lists`); NEON is baseline.
        unsafe {
            sum_neon(w, src, dst, l)
        }
        #[cfg(not(any(target_arch = "aarch64", all(target_arch = "x86_64", target_feature = "avx2"))))]
        // SAFETY: per the caller.
        unsafe {
            sum_plain(w, src, dst, l)
        }
    }
}

/// `Rows::sum`, portable (tests: the reference).
#[allow(dead_code)]
unsafe fn sum_plain(w: *const u8, src: *const Extra, dst: *mut Extra, l: Found) {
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
unsafe fn sum512(w: *const u8, src: *const Extra, dst: *mut Extra, l: Found) {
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
unsafe fn sum256(w: *const u8, src: *const Extra, dst: *mut Extra, l: Found) {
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
unsafe fn sum_neon(w: *const u8, src: *const Extra, dst: *mut Extra, l: Found) {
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
    /// Per perspective: `gone` rows to subtract, then up to `n` those to add.
    row: [[u32; 2 * LIST + 32]; 2],
    gone: usize,
    n: usize,
}
const LIST: usize = 8 * 64;

impl Lists {
    fn new() -> Box<Self> {
        Box::new(Lists { row: [[0; 2 * LIST + 32]; 2], gone: 0, n: 0 })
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

impl Clone for State {
    fn clone(&self) -> Self {
        State { plies: self.plies.clone(), entries: self.entries.clone(), lists: Lists::new() }
    }
}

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

    /// `movegen::threat_maps` for colour `by` of ply `top`, whose board is `b`, once `update` has worked it out.
    #[inline(always)]
    pub(crate) fn maps(&self, b: &BoardBB, top: usize, by: usize) -> ThreatMaps {
        let (att, p) = (&self.plies[top].last().att, &b.pieces[by]);
        let union = |mut x: u64| {
            let mut m = 0;
            while x != 0 {
                m |= att[x.trailing_zeros() as usize];
                x &= x - 1;
            }
            m
        };
        let pawn = if by == 0 { (p[0] << 7) & NOT_H | (p[0] << 9) & NOT_A } else { (p[0] >> 9) & NOT_H | (p[0] >> 7) & NOT_A };
        let king = if p[5] == 0 { 0 } else { king_attacks(p[5].trailing_zeros() as usize) };
        let minor = pawn | union(p[1] | p[2]);
        let rook = minor | union(p[3]);
        ThreatMaps { pawn, minor, rook, all: rook | union(p[4]) | king }
    }

    /// Works out ply `top`, whose board is `b`. `known`: the last ply below it whose sums are those of its board, if
    /// any. `mirror`: whether each perspective's king is on files e-h.
    #[inline(never)]
    pub(crate) fn update(&mut self, rows: &Rows, b: &BoardBB, squares: &[Option<Piece>; 64], top: usize, known: Option<usize>, mirror: [bool; 2]) {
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
        // Start from the position with fewer squares changed: the last one known below, or the last one on this ply.
        let (mut from, mut old) = unsafe { (ply as *const Ply, &(*ply).seen[(*ply).last & 1]) };
        let mut at = changed(old, new);
        if let Some(k) = known {
            let below = &self.plies[k];
            let than = changed(below.last(), new);
            if than.count_ones() < at.count_ones() {
                (from, old, at) = (below, below.last(), than);
            }
        }
        let moved = attack_sets(b, old, at, new);
        let new = &*new;
        let flip = [0, 1].map(|p| if mirror[p] { 7 } else { 0 } ^ if p == 1 { 56 } else { 0 });
        let l = &mut *self.lists;
        let same = [0, 1].map(|p| old.mirror[p] == mirror[p]);
        if same != [false; 2] {
            differences(rows, b, old, new, at, moved, flip, l);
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
                differences(rows, b, seen, new, changed(seen, new), !0, flip, l);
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
        let (subs, adds) = self.row[p][..self.n].split_at(self.gone);
        // SAFETY: per the caller.
        unsafe { rows.sum(from, to, Found { subs, adds }) }
    }

    /// Once the rows are found: starts loading them.
    #[inline(always)]
    fn listed(&mut self, rows: &Rows) {
        assert!(self.gone <= self.n && self.n <= 2 * LIST);
        let w = rows.w.as_ptr() as *const u8;
        for row in &self.row {
            row[..self.n].iter().for_each(|&at| prefetch(w.wrapping_add(at as usize)));
        }
    }
}

const NOT_A: u64 = !0x0101_0101_0101_0101;
const NOT_H: u64 = !0x8080_8080_8080_8080;

/// Fills `new.att` (see there) from that of `old`, which differs on the squares `at`. A set can only have changed if it
/// held one of these squares. Returns the knights and sliders of which that is true, or which stand on one.
#[inline(always)]
fn attack_sets(b: &BoardBB, old: &Seen, at: u64, new: &mut Seen) -> u64 {
    #[cfg(target_arch = "x86_64")]
    if fast::enabled() {
        // SAFETY: the CPU features were checked.
        return unsafe { fast::attack_sets(b, old, at, new) };
    }
    attack_sets_plain(b, old, at, new)
}

fn attack_sets_plain(b: &BoardBB, old: &Seen, at: u64, new: &mut Seen) -> u64 {
    let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; 16 vectors are the 64 sets.
    let untouched = unsafe {
        use std::arch::x86_64::*;
        let (from, to) = (old.att.as_ptr() as *const __m256i, new.att.as_mut_ptr() as *mut __m256i);
        let (at, mut m) = (_mm256_set1_epi64x(at as i64), 0u64);
        for i in 0..16 {
            let v = _mm256_load_si256(from.add(i));
            _mm256_store_si256(to.add(i), v);
            let none = _mm256_cmpeq_epi64(_mm256_and_si256(v, at), _mm256_setzero_si256());
            // Turned, not shifted into place: one instruction for any place.
            m = (m | _mm256_movemask_pd(_mm256_castsi256_pd(none)) as u64).rotate_right(4);
        }
        m
    };
    #[cfg(not(target_feature = "avx2"))]
    let untouched = {
        new.att = old.att;
        (0..64).fold(0, |m, s| m | ((old.att[s] & at == 0) as u64) << s)
    };
    let moved = (both(1) | both(2) | both(3) | both(4)) & (at | !untouched);
    let mut x = moved & at & both(1);
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        new.att[s] = knight_attacks(s);
    }
    let (diag, ortho) = (both(2) | both(4), both(3) | both(4));
    x = moved & (diag | ortho);
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let k = (diag >> s & 1 | (ortho >> s & 1) << 1) as usize;
        #[cfg(target_feature = "avx2")]
        let a = crate::bitboard::slider_attacks(s, k, new.occ);
        #[cfg(not(target_feature = "avx2"))]
        let a = if k & 1 != 0 { bishop_attacks(s, new.occ) } else { 0 } | if k & 2 != 0 { rook_attacks(s, new.occ) } else { 0 };
        new.att[s] = a;
    }
    moved
}

/// The relations of `old` that `new` lacks and the reverse, into `l`. A relation whose victim or attacker was replaced
/// by another piece is in both. `at`: where the two boards differ; `moved`: the knights and sliders to look at.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn differences(rows: &Rows, b: &BoardBB, old: &Seen, new: &Seen, at: u64, moved: u64, flip: [usize; 2], l: &mut Lists) {
    #[cfg(target_arch = "x86_64")]
    if fast::enabled() {
        // SAFETY: the CPU features were checked.
        unsafe { fast::differences(old, new, at, flip, l) };
        return l.listed(rows);
    }
    differences_plain(b, old, new, at, moved, flip, l);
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

fn differences_plain(b: &BoardBB, old: &Seen, new: &Seen, at: u64, moved: u64, flip: [usize; 2], l: &mut Lists) {
    // What went and what came, by attacker. Branches on whether something did are hard to predict: appended always,
    // counted if so.
    let (mut gone, mut came) = (Changes::new(), Changes::new());
    let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
    // Knights and sliders of the new board: their sets are compared.
    let mut x = moved & (both(1) | both(2) | both(3) | both(4));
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
    let mut pairs = [const { std::mem::MaybeUninit::uninit() }; 2 * LIST + 8];
    let g = gone.pairs(&old.codes, &mut pairs, 0);
    let n = came.pairs(&new.codes, &mut pairs, g);
    assert!(n <= 2 * LIST);
    (l.gone, l.n) = (g, n);
    #[cfg(target_feature = "avx2")]
    // SAFETY: the first `n` were written; both lists have room for `n` rounded up to 8.
    unsafe {
        numbers256(pairs.as_ptr() as *const u32, n, flip, l)
    };
    #[cfg(not(target_feature = "avx2"))]
    for p in 0..2 {
        for (to, pair) in l.row[p].iter_mut().zip(&pairs[..n]) {
            // SAFETY: the first `n` were written.
            let [a, attacker, v, victim] = unsafe { pair.assume_init() }.to_le_bytes().map(|x| x as usize);
            *to = (file_row(attacker ^ 8 * p, a ^ flip[p], victim ^ 8 * p, v ^ flip[p]) * COLS) as u32;
        }
    }
}

/// `fast::row` for `n` relations (`Changes::pairs`) and both perspectives, eight at a time.
#[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
#[inline(always)]
unsafe fn numbers256(pairs: *const u32, n: usize, flip: [usize; 2], l: &mut Lists) {
    use std::arch::x86_64::*;
    #[repr(C, align(16))]
    struct T([u8; 16]);
    /// Tables by code: `fast::FIRST` / 64, `fast::LOG`, `fast::BITS` with its bit 15 as bit 7, `VICTIM`.
    static BY_CODE: [T; 4] = {
        let mut t = [const { T([0; 16]) }; 4];
        let mut i = 0;
        while i < 16 {
            t[0].0[i] = (fast::FIRST.0[i] / 64) as u8;
            t[1].0[i] = fast::LOG.0[i] as u8;
            t[2].0[i] = (fast::BITS.0[i] & 31 | fast::BITS.0[i] >> 15 << 7) as u8;
            t[3].0[i] = VICTIM[i];
            i += 1;
        }
        t
    };
    static STEP: [T; 2] = [T(fast::PART), T(fast::STEPS_BY_PARTS)];
    // SAFETY: AVX2 is enabled for the whole build; loads and stores per the caller.
    unsafe {
        let table = |t: &T| _mm256_broadcastsi128_si256(_mm_load_si128(t.0.as_ptr() as *const __m128i));
        let [first, log, bits, victims] = [0, 1, 2, 3].map(|i| table(&BY_CODE[i]));
        let (part, steps) = (table(&STEP[0]), table(&STEP[1]));
        let set = |x: u32| _mm256_set1_epi32(x as i32);
        let (low, high, zero) = (set(0xffff), set(0xffff_0000), _mm256_setzero_si256());
        for p in 0..2 {
            let turn = set(flip[p] as u32 * 0x1_0001 | p as u32 * 0x0800_0800);
            for i in (0..n).step_by(8) {
                let x = _mm256_xor_si256(_mm256_loadu_si256(pairs.add(i) as *const __m256i), turn);
                // By halves of each lane: attacker and victim, then files and ranks.
                let files = _mm256_and_si256(x, set(0x0007_0007));
                let ranks = _mm256_and_si256(_mm256_srli_epi32::<3>(x), set(0x0007_0007));
                let v = _mm256_blend_epi16::<0b1010_1010>(_mm256_srli_epi32::<16>(files), ranks);
                let a = _mm256_blend_epi16::<0b1010_1010>(files, _mm256_slli_epi32::<16>(ranks));
                let d = _mm256_sub_epi16(v, a);
                let (df, dr) = (_mm256_slli_epi32::<16>(d), _mm256_and_si256(d, high));
                let u = _mm256_shuffle_epi8(part, _mm256_and_si256(d, set(0x0007_0007)));
                let step = _mm256_shuffle_epi8(steps, _mm256_and_si256(_mm256_or_si256(u, _mm256_srli_epi32::<14>(u)), set(15)));
                let place = _mm256_blendv_epi8(set(24), set(16), _mm256_cmpeq_epi32(df, dr));
                let place = _mm256_blendv_epi8(place, set(8), _mm256_cmpeq_epi32(df, zero));
                let place = _mm256_or_si256(place, _mm256_srli_epi32::<16>(ranks));
                let place = _mm256_blendv_epi8(place, _mm256_and_si256(v, low), _mm256_cmpeq_epi32(dr, zero));
                // The bytes above the lowest are to read as zero.
                let attacker = _mm256_or_si256(_mm256_and_si256(_mm256_srli_epi32::<8>(x), set(15)), set(0x8080_8000));
                let victim = _mm256_or_si256(_mm256_srli_epi32::<24>(x), set(0x8080_8000));
                let by = |t| _mm256_shuffle_epi8(t, attacker);
                let bits = by(bits);
                let place = _mm256_blendv_epi8(place, step, _mm256_srai_epi32::<31>(_mm256_slli_epi32::<24>(bits)));
                let place = _mm256_and_si256(place, _mm256_and_si256(bits, set(31)));
                let square = _mm256_sllv_epi32(_mm256_and_si256(x, set(63)), by(log));
                let pair = _mm256_add_epi32(_mm256_add_epi32(_mm256_slli_epi32::<6>(by(first)), square), place);
                let ten = _mm256_add_epi32(_mm256_slli_epi32::<3>(pair), _mm256_slli_epi32::<1>(pair));
                let row = _mm256_add_epi32(ten, _mm256_shuffle_epi8(victims, victim));
                _mm256_storeu_si256(l.row[p].as_mut_ptr().add(i) as *mut __m256i, _mm256_slli_epi32::<{ COLS.trailing_zeros() as i32 }>(row));
            }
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

    /// Writes the pairs, as square and code of the attacker and of the victim, a byte each, from entry `i` on; returns the
    /// entry behind them.
    #[inline(always)]
    fn pairs(&mut self, codes: &Codes, to: &mut [std::mem::MaybeUninit<u32>; 2 * LIST + 8], mut i: usize) -> usize {
        // SAFETY: the first `n` entries were written, and entry `n` is written here. A set in them is not empty, and has at
        // most 8 squares; at most 64 attackers are listed.
        unsafe {
            self.of[self.n].write((0, 0));
            debug_assert!(self.n <= 64);
            let (mut e, mut left) = (0, self.of[0].assume_init().0);
            while left != 0 {
                let (a, v) = (self.of.get_unchecked(e).assume_init().1 & 63, left.trailing_zeros() as usize);
                let of = |s: usize| s as u32 | (*codes.get_unchecked(s) as u32) << 8;
                to.get_unchecked_mut(i).write(of(a) | of(v) << 16);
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
    pub(super) struct A<T>(pub(super) T);
    static SQ: A<[u8; 64]> = {
        let mut t = [0; 64];
        let mut i = 0;
        while i < 64 {
            t[i] = i as u8;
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

    /// `attack_sets_plain`, eight pieces at a time, and the sets of pawns and kings.
    #[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512vbmi,avx512vbmi2,gfni,bmi1,bmi2,popcnt,lzcnt")]
    pub(super) unsafe fn attack_sets(b: &BoardBB, old: &Seen, at: u64, new: &mut Seen) -> u64 {
        let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
        let (knights, bishops, rooks, queens) = (both(1), both(2), both(3), both(4));
        let mut touched = 0u64;
        for r in 0..8 {
            // SAFETY: the features are enabled; a whole eighth of the sets.
            let m = unsafe { _mm512_test_epi64_mask(_mm512_load_si512(old.att.as_ptr().add(8 * r) as *const __m512i), _mm512_set1_epi64(at as i64)) };
            touched = (touched | m as u64).rotate_right(8);
        }
        let all = (knights | bishops | rooks | queens) & (touched | at);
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
                attack_sets_plain(b, old, at, new);
            } else {
                let occ = new.occ;
                // Bit i: about the i-th of these pieces in square order.
                let of = |m: u64| _pext_u64(m, all) as u32;
                let (kn, kd, ko) = (of(knights), of(bishops | queens), of(rooks | queens));
                let squares = _mm512_castsi512_si128(_mm512_maskz_compress_epi8(all, load(SQ.0.as_ptr())));
                let ranks = load(RANKS.0.as_ptr());
                let set = |x: u64| _mm512_set1_epi64(x as i64);
                // Mirrors every rank: bit i of each byte to bit 7 - i.
                let mirror = |v| _mm512_gf2p8affine_epi64_epi8::<0>(v, _mm512_set1_epi64(0x8040_2010_0804_0201u64 as i64));
                let batch = |sq8: __m128i, i: u32| -> __m512i {
                    let (kn, kd, ko) = ((kn >> i) as u8, (kd >> i) as u8, (ko >> i) as u8);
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
                    _mm512_mask_ternarylogic_epi64::<0b1111_1110>(a, ko, a2, a3)
                };
                sets[0] = batch(squares, 0);
                if n > 8 {
                    sets[1] = batch(_mm_srli_si128::<8>(squares), 8);
                }
            }
            // By square, a rank at a time.
            let (wp, bp, kings) = (b.pieces[0][0], b.pieces[1][0], both(5));
            let mut nth = _mm512_setr_epi64(0, 1, 2, 3, 4, 5, 6, 7);
            for r in 0..8 {
                let of = |m: u64| (m >> (8 * r)) as u8;
                let to = new.att.as_mut_ptr().add(8 * r);
                let was = _mm512_load_si512(old.att.as_ptr().add(8 * r) as *const __m512i);
                let v = if slow {
                    _mm512_loadu_si512(to as *const __m512i)
                } else {
                    let i = _mm512_maskz_expand_epi64(of(all), nth);
                    nth = _mm512_add_epi64(nth, _mm512_set1_epi64(of(all).count_ones() as i64));
                    _mm512_mask_mov_epi64(was, of(all), _mm512_permutex2var_epi64(sets[0], i, sets[1]))
                };
                let v = _mm512_mask_load_epi64(v, of(wp), steps.add(64 * r) as *const i64);
                let v = _mm512_mask_load_epi64(v, of(bp), steps.add(512 + 64 * r) as *const i64);
                let v = _mm512_mask_load_epi64(v, of(kings), steps.add(1024 + 64 * r) as *const i64);
                _mm512_storeu_si512(to as *mut __m512i, v);
            }
        }
        all
    }

    /// Our own order of the rows: a row's number from sums and small tables. By code: the first pair of an attacker, the
    /// logarithm of the places for each square it can stand on, and which bits of the victim's direction and distance
    /// make up the place; bit 15 for the pieces that make single steps (`STEP`), the others have `slide`.
    pub(super) const FIRST: A<[u16; 32]> = A({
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
    pub(super) const ROWS: usize = (FIRST.0[13] as usize + (64 << LOG.0[13])) * 10;
    pub(super) const LOG: A<[u16; 32]> = A([1, 3, 4, 4, 5, 3, 0, 0, 1, 3, 4, 4, 5, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    pub(super) const BITS: A<[u16; 32]> = A({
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
    /// Two bits for a difference of files or ranks (& 7): different for those of a king's step, and for those of a
    /// knight's jump.
    pub(super) const PART: [u8; 16] = [2, 1, 2, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    /// By `PART` of the files | `PART` of the ranks << 2: a number below 8, different for all steps of a king and for all
    /// of a knight; odd for those of a pawn to the right.
    pub(super) const STEPS_BY_PARTS: [u8; 16] = [4, 5, 0, 4, 6, 7, 1, 5, 2, 3, 0, 0, 6, 7, 0, 0];
    /// The same by `ranks up & 7 | files right & 7`, 3 bits each.
    const STEP: A<[u8; 64]> = A({
        let mut t = [0; 64];
        let mut i = 0;
        while i < 64 {
            t[i] = STEPS_BY_PARTS[(PART[i % 8] | PART[i / 8] << 2) as usize];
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
    pub(super) unsafe fn differences(old: &Seen, new: &Seen, at: u64, flip: [usize; 2], l: &mut Lists) {
        // SAFETY: the features are enabled; all loads are of whole arrays' eighths.
        unsafe {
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
                            let one = Found { subs: &[], adds: &[(row * COLS) as u32] };
                            // SAFETY: two valid sums.
                            unsafe { sum_plain(rows.w.as_ptr() as *const u8, &src, out, one) };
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
mod tests {
    use super::*;
    use crate::nnue::{evaluate_acc, Active, Network, NnueState};
    use crate::tt::splitmix64;
    use crate::{Board, Color, PieceType};
    use std::sync::{Arc, OnceLock};

    /// A file of rows for the net `net`, from a value for each row and column.
    fn file(net: &[u8], value: impl Fn(usize, usize) -> i8) -> Vec<u8> {
        let mut b = MAGIC.to_vec();
        b.extend([1, 0]);
        b.extend((COLS as u16).to_le_bytes());
        b.extend((ROWS as u32).to_le_bytes());
        b.extend([0; 4]);
        for r in 0..ROWS {
            b.extend((0..COLS).map(|c| value(r, c) as u8));
        }
        seal(&mut b, net);
        b
    }

    fn seal(b: &mut [u8], net: &[u8]) {
        let sum = adler32([net, &b[HEADER..]]);
        b[12..16].copy_from_slice(&sum.to_le_bytes());
    }

    /// A value in -most..=most that looks random.
    fn value(r: usize, c: usize, most: i64) -> i8 {
        let mut x = (r * COLS + c) as u64;
        ((splitmix64(&mut x) >> 1) as i64 % (2 * most + 1) - most) as i8
    }

    fn embedded_file() -> &'static [u8] {
        crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).0
    }

    /// The embedded net with rows of values up to 9, which leave its evaluations below the limit; and, as a joined file,
    /// with rows of up to 127.
    fn nets() -> [Arc<Network>; 2] {
        static NETS: OnceLock<[Arc<Network>; 2]> = OnceLock::new();
        NETS.get_or_init(|| {
            [9, 127].map(|most| {
                let rows = file(embedded_file(), |r, c| value(r, c, most));
                Arc::new(Network::from_bytes(&[embedded_file(), &rows].concat()).unwrap())
            })
        })
        .clone()
    }

    #[test]
    fn adler32_is_the_standard_one() {
        assert_eq!(adler32([b"Wiki", b"pedia"]), 0x11E6_0398);
        let long: Vec<u8> = (0..20_011u32).map(|i| if i < 9000 { 255 } else { (i * i >> 7) as u8 }).collect();
        let (mut a, mut b) = (1u32, 0u32);
        for &x in &long {
            a = (a + x as u32) % 65521;
            b = (b + a) % 65521;
        }
        for cut in [0, 1, 4096, 5000, 8192, 20_011] {
            assert_eq!(adler32([&long[..cut], &long[cut..]]), b << 16 | a);
        }
    }

    #[test]
    fn rows_go_where_they_belong() {
        let net = b"some net";
        let rows = Rows::from_bytes(&file(net, |r, c| value(r, c, 127)), net, |q| q).unwrap();
        for (code, from) in FROM.iter().enumerate() {
            for (a, f) in from.iter().enumerate() {
                for v in (0..64).filter(|v| f.reach >> v & 1 == 1) {
                    let victim = [0, 1, 2, 3, 4, 8, 9, 10, 11, 12][(a + v) % 10];
                    let mut got = Extra::ZERO;
                    let one = Found { subs: &[], adds: &[(row(code, a, victim, v) * COLS) as u32] };
                    // SAFETY: two valid sums, a row of the net.
                    unsafe { sum_plain(rows.w.as_ptr() as *const u8, &Extra::ZERO, &mut got, one) };
                    let r = file_row(code, a, victim, v);
                    for c in 0..COLS {
                        let to = Extra::at(lane(c / (COLS / 2) * (H / 2) + c % (COLS / 2))).unwrap();
                        assert_eq!(got.0[to], value(r, c, 127) as i16);
                    }
                }
            }
        }
    }

    #[test]
    fn files_that_do_not_fit_are_refused() {
        let net = b"some net";
        let good = file(net, |r, c| value(r, c, 127));
        let error = |change: &dyn Fn(&mut Vec<u8>)| {
            let mut b = good.clone();
            change(&mut b);
            Rows::from_bytes(&b, net, |q| q).err().unwrap()
        };
        assert!(Rows::from_bytes(&good, net, |q| q).is_ok());
        assert!(Rows::from_bytes(&good, b"some nut", |q| q).err().unwrap().contains("checksum"));
        assert!(error(&|b| b[99] ^= 1).contains("checksum"));
        assert!(error(&|b| b[0] = 0).contains("header"));
        assert!(error(&|b| b[4] = 2).contains("header"));
        assert!(error(&|b| b.truncate(5)).contains("header"));
        assert!(error(&|b| b.push(0)).contains("bytes"));
        assert!(error(&|b| b.truncate(b.len() - 1)).contains("bytes"));
        assert!(error(&|b| b[8] ^= 1).contains("bytes"));
        assert!(error(&|b| {
            b[HEADER + 12_345] = 0x80;
            seal(b, net);
        })
        .contains("value"));
        let other = if COLS == 512 { 256 } else { 512 };
        assert!(error(&|b| {
            b.resize(HEADER + ROWS * other, 0);
            b[6..8].copy_from_slice(&(other as u16).to_le_bytes());
        })
        .contains("columns"));
        // A place outside the first block.
        assert!(Rows::from_bytes(&good, net, |q| H / 2 - 1 - q).is_err());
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
        let rows = Rows::from_bytes(&file(b"", |r, c| value(r, c, 127)), b"", |q| q).unwrap();
        let mut state = State::new(true);
        let mut x = 11u64;
        let mut known = vec![None; 40];
        let mut b = Board::new();
        for i in 0..3000 {
            let mut rnd = |n: u64| splitmix64(&mut x) % n;
            if i % 7 == 0 {
                b = Board::new();
                let most = [8, 20, 31, 62][rnd(4) as usize];
                for color in [Color::White, Color::Black] {
                    while !b.squares.contains(&Some(Piece { color, kind: PieceType::King })) {
                        let s = rnd(64) as usize;
                        if b.squares[s].is_none() {
                            b.squares[s] = Some(Piece { color, kind: PieceType::King });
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
            state.update(&rows, &b.bb, &b.squares, top, below, mirror);
            known[top] = Some(top);
            let want = from_scratch(&rows, &b);
            for p in 0..2 {
                assert!(state.sums(top)[p].0 == want[p].0, "position {i}, side {p}");
            }
            for c in [Color::White, Color::Black] {
                assert_eq!(state.maps(&b.bb, top, c as usize), crate::movegen::fresh_threat_maps(&b, c));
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
        let color = [Color::White, Color::Black][rnd(2) as usize];
        b.squares[s] = (rnd(8) > 0 && (kind != Pawn || (8..56).contains(&s))).then_some(Piece { color, kind });
    }

    /// Evaluates the board as it stands and compares with a fresh state's and with the sums from the definition.
    fn check(net: &Arc<Network>, board: &Board) -> i32 {
        let e = board.nnue.as_ref().unwrap().evaluate_board(board);
        assert_eq!(e, NnueState::<Active>::new(net.clone(), board).evaluate_board(board));
        let all = net.refresh_with_relations(board);
        assert_eq!(e, evaluate_acc(net, &all, board.side_to_move, board.bb.occ_all().count_ones()));
        for c in [Color::White, Color::Black] {
            assert_eq!(crate::movegen::threat_maps(board, c), crate::movegen::fresh_threat_maps(board, c));
        }
        e
    }

    /// Random walks through real moves that evaluate at random plies (so by updates over several plies), before and
    /// after passing the turn, and children that are taken back at once (whose accumulators are not stored).
    #[test]
    fn walks_match_the_definition() {
        let mut seed = 77u64;
        let mut starts: Vec<&str> = crate::uci::BENCH_FENS.iter().copied().step_by(3).collect();
        starts.extend([
            "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 w - - 0 1",
            "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 b - - 0 1",
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
            "8/2k5/8/8/3K4/8/8/8 b - - 0 1",
            "k7/8/8/3pP3/8/8/8/7K w - d6 0 1",
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ w - - 0 1",
            "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ b - - 0 1",
            "rnbqkb1r/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3",
            "4k3/P7/8/8/8/8/p7/4K3 w - - 0 1",
            "nnnnk3/nnnn4/8/8/8/8/4NNNN/3KNNNN w - - 0 1",
            "k1rrrrrr/1rrr4/8/8/8/8/4RRR1/RRRRRR1K w - - 0 1",
            "r3k2r/pppqbppp/2npbn2/4p3/4P3/2NPBN2/PPPQBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1",
            "3k4/8/2pp4/8/3K4/8/4PP2/8 w - - 0 1",
        ]);
        let (mut moves, mut evals) = (Vec::new(), std::collections::HashSet::new());
        // Positions, those in check, turns passed; promotions, en passant, castling, kings across the middle.
        let mut seen = [0u32; 7];
        for (i, fen) in starts.iter().flat_map(|f| [f; 4]).enumerate() {
            let net = &nets()[i % 2];
            let mut rnd = |n: u64| splitmix64(&mut seed) % n;
            let mut board = Board::new();
            board.set_fen(fen);
            board.attach_nnue(Some(net.clone()));
            let mut undo = Vec::new();
            for ply in 0..200 {
                let in_check = board.is_in_check(board.side_to_move);
                if ply == 0 || rnd(3) == 0 {
                    if i % 2 == 0 {
                        evals.insert(check(net, &board));
                    } else {
                        check(net, &board);
                    }
                    seen[0] += 1;
                    seen[1] += in_check as u32;
                }
                if !in_check && rnd(4) == 0 {
                    // What the search does for a null move, as far as evaluations go.
                    board.side_to_move = board.side_to_move.opposite();
                    check(net, &board);
                    board.side_to_move = board.side_to_move.opposite();
                    seen[2] += 1;
                }
                if !undo.is_empty() && rnd(7) == 0 {
                    let (m, u) = undo.pop().unwrap();
                    board.undo_move(m, u);
                    continue;
                }
                board.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                for _ in 0..rnd(4) {
                    let mv = moves[rnd(moves.len() as u64) as usize];
                    let u = board.make_move(mv);
                    check(net, &board);
                    board.undo_move(mv, u);
                }
                let mut mv = moves[rnd(moves.len() as u64) as usize];
                if rnd(2) == 0 {
                    // Else hardly any are met.
                    mv = moves.iter().copied().find(|m| m.is_en_passant() || m.is_castle()).unwrap_or(mv);
                }
                let king = board.squares[mv.from() as usize].unwrap().kind == PieceType::King;
                for (n, is) in [mv.promotion().is_some(), mv.is_en_passant(), mv.is_castle(), king && (mv.from() & 7 >= 4) != (mv.to() & 7 >= 4)].into_iter().enumerate() {
                    seen[3 + n] += is as u32;
                }
                let u = board.make_move(mv);
                undo.push((mv, u));
            }
        }
        eprintln!("walks: positions, in check, turns passed, promotions, en passant, castling, kings across the middle: {seen:?}; {} different evaluations", evals.len());
        assert!(seen.iter().all(|&n| n > 0) && evals.len() > 1000);
    }

    /// No position can take an accumulator with the embedded rows beyond 16 bits: a bound per lane from what one piece
    /// on each of 32 squares can add at most, alone and by all it could attack.
    #[test]
    fn embedded_sums_fit_their_lanes() {
        if EMBEDDED.is_empty() {
            return;
        }
        let net = Network::embedded_as_file();
        let (rows, ft) = (&EMBEDDED[HEADER..], net.ft_i16());
        let mut most = 0;
        for sign in [1i32, -1] {
            // By square and column.
            let mut best = vec![[0i32; COLS]; 64];
            for (code, from) in FROM.iter().enumerate().filter(|(c, _)| c % 8 < 6) {
                for (a, f) in from.iter().enumerate() {
                    let mut sum = [0i32; COLS];
                    // A ray holds one victim at most, and so does each other square.
                    let mut rays = std::collections::BTreeMap::<(i32, i32), [i32; COLS]>::new();
                    for v in (0..64).filter(|v| f.reach >> v & 1 == 1) {
                        let (df, dr) = ((v % 8) as i32 - (a % 8) as i32, (v / 8) as i32 - (a / 8) as i32);
                        let far = matches!(code % 8, 2..=4);
                        let ray = rays.entry(if far { (df.signum(), dr.signum()) } else { (df, dr) }).or_insert([0; COLS]);
                        for victim in [0, 1, 2, 3, 4, 8, 9, 10, 11, 12] {
                            let r = file_row(code, a, victim, v) * COLS;
                            ray.iter_mut().zip(&rows[r..r + COLS]).for_each(|(m, &x)| *m = (*m).max(sign * x as i8 as i32));
                        }
                    }
                    for ray in rays.values() {
                        sum.iter_mut().zip(ray).for_each(|(s, x)| *s += x);
                    }
                    let own = net.most_of_piece(&ft, code, a, sign);
                    for c in 0..COLS {
                        best[a][c] = best[a][c].max(sum[c] + own[c / (COLS / 2) * (H / 2) + c % (COLS / 2)]);
                    }
                }
            }
            for c in 0..COLS {
                let mut by_square: Vec<i32> = best.iter().map(|b| b[c]).collect();
                by_square.sort_unstable_by_key(|&x| -x);
                let bias = sign * net.bias(c / (COLS / 2) * (H / 2) + c % (COLS / 2)) as i32;
                most = most.max(bias + by_square[..32].iter().sum::<i32>());
            }
        }
        eprintln!("no lane can go beyond {most} of 32767");
        assert!(most <= 32767, "an accumulator lane could overflow ({most})");
    }
}
