//! Attack inputs of the head's first layer (nets trained with `--wide`, docs/net-inputs-1226.md on branch
//! net-inputs-1226): what the plain attack sets of both sides say about the board, as sparse features whose rows
//! are added to z1. All of it follows from one attack pass over the pieces (current occupancy, no x-rays, no pins):
//!
//! - State: one feature per non-king piece: its cheapest attacker (none, pawn, minor, rook, queen or king) and its
//!   defence (none, a pawn, only others). Not attacked but defended: no feature.
//! - King: for each king two patterns over its 8 neighbour squares: attacked by the enemy; attacked by the enemy
//!   and defended by nothing but the king.
//! - Mobility: per knight, bishop, rook and queen the number of squares it attacks that hold no own piece and that
//!   no enemy pawn attacks.
//!
//! Squares and colours are seen from the side to move. `list` finds the rows of a position before the accumulator
//! is updated and starts loading them, `Rows::sum` adds them afterwards.
//!
//! The trainer keeps the rows on the grid of the first layer's weights, multiples of 1/64 within +-63, so a row is
//! `H1` bytes and the sum is exact: a row counts like one more input byte of 127 in that layer.

#[cfg(not(target_feature = "avx2"))]
use crate::bitboard::{bishop_attacks, rook_attacks};
use crate::bitboard::{king_attacks, knight_attacks, BoardBB};
use crate::hugemem::HugeBuf;
use crate::movegen::ThreatMaps;
use crate::nnue::head::{hot_table, H1};

/// Rows of the trainer's `<net>.thr` before these (older inputs, zero here).
const BEFORE: usize = 1816;
/// Its rows: states `(attacker * 3 + defence) * 768 + colour * 384 + kind * 64 + square`, kings `colour * 512 +
/// pattern kind * 256 + pattern`, mobility `colour * 128 + (kind - 1) * 32 + squares`.
const FILE_KING: usize = 15 * 768;
const FILE_MOB: usize = FILE_KING + 2 * 512;
const FILE_ROWS: usize = FILE_MOB + 256;
/// Bytes of the rows in a net file, behind the net.
pub(crate) const BYTES: usize = (BEFORE + FILE_ROWS) * H1 * 2;

/// Our order. States: `state << 7 | colour << 6 | square`, `state` = attacker | defence << 3 | kind << 5, so what
/// pieces on different squares read lies in different cache sets. Row 0 (a pawn on the first rank) is all zero.
const KING: usize = 1 << 15;
const MOB: usize = KING + 1024;
const ROWS: usize = MOB + 256;

/// Neuron `n` of a row is at byte `place(n)`: the two halves alternate, so that both can be summed in 16 bits
/// without a shuffle (`sum`). There the bytes of the first half carry `BIAS`, which keeps the sum of two rows
/// within an unsigned byte.
const PAIRS: bool = cfg!(all(target_arch = "x86_64", target_feature = "avx2"));
const BIAS: i32 = if PAIRS { 64 } else { 0 };
const fn place(n: usize) -> usize {
    if PAIRS { n % (H1 / 2) * 2 + n / (H1 / 2) } else { n }
}

/// One row. The table starts on a cache line, so none straddles two.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Row([i8; H1]);

/// The rows a position reads. Behind them `idx` holds row 0 up to entry `steps()`: most positions have 20 to 32
/// rows, and one more row costs less than a loop whose length cannot be predicted.
#[repr(C, align(64))]
pub(crate) struct List {
    idx: [std::mem::MaybeUninit<u16>; 128],
    n: usize,
}
/// 2 kings with 2 rows, 30 pieces with 2, and what `end` writes behind them.
const _: () = assert!(4 + 60 + 32 <= 128);

impl List {
    #[inline(always)]
    pub(crate) fn new() -> Self {
        List { idx: [std::mem::MaybeUninit::uninit(); 128], n: 0 }
    }

    /// The list ends after `n` entries: zeros behind them.
    #[inline(always)]
    fn end(&mut self, n: usize) {
        assert!(n <= 96);
        self.idx[n..n + 32].fill(std::mem::MaybeUninit::new(0));
        self.n = n;
    }

    #[inline(always)]
    fn steps(&self) -> usize {
        if self.n <= 32 { 32 } else { self.n.next_multiple_of(8) }
    }

    #[inline(always)]
    fn rows(&self) -> &[u16] {
        // SAFETY: `end` (or `avx512::list`) wrote the entries up to `n + 32`, which `steps()` does not pass.
        unsafe { std::slice::from_raw_parts(self.idx.as_ptr() as *const u16, self.steps()) }
    }
}

/// What the pass also knows: per colour, its attacks as `movegen::threat_maps` gives them.
pub(crate) type Maps = [ThreatMaps; 2];
pub(crate) const NO_MAPS: Maps = [ThreatMaps { pawn: 0, minor: 0, rook: 0, all: 0 }; 2];

pub(crate) struct Rows(HugeBuf<Row>);

impl Clone for Rows {
    fn clone(&self) -> Self {
        Rows(self.0.clone())
    }
}

impl Rows {
    pub(crate) fn from_bytes(b: &[u8]) -> Result<Self, String> {
        if b.len() != BYTES {
            return Err("not the rows of a --wide net".into());
        }
        let (old, new) = b.split_at(BEFORE * H1 * 2);
        if old.iter().any(|&x| x != 0) {
            return Err("a net with older threat or pawn rows".into());
        }
        let word = |r: usize, n: usize| i16::from_le_bytes([new[2 * (r * H1 + n)], new[2 * (r * H1 + n) + 1]]);
        // SAFETY: all-zero is a valid `Row`.
        let mut t = unsafe { hot_table::<Row>(ROWS) };
        for (i, row) in t.iter_mut().enumerate().take(ROWS) {
            let file = if i >= KING {
                Some(FILE_KING + i - KING)
            } else {
                let (state, c, s) = (i >> 7, i >> 6 & 1, i & 63);
                let (a, d, k) = (state & 7, state >> 3 & 3, state >> 5);
                (a < 5 && d < 3 && k < 5 && !(k == 0 && s < 8)).then(|| (a * 3 + d) * 768 + c * 384 + k * 64 + s)
            };
            for n in 0..H1 {
                let v = file.map_or(0, |r| word(r, n) as i32);
                // W1's grid: 8192 in the file is 1, and 1/64 is one step.
                if v % 128 != 0 || v.abs() > 63 * 128 {
                    return Err(format!("a wide row holds {v}: not a multiple of 1/64 within +-63/64"));
                }
                let p = place(n);
                row.0[p] = (v / 128 + if p % 2 == 0 { BIAS } else { 0 }) as i8;
            }
        }
        Ok(Rows(t))
    }

    /// Start loading row `i`. A hint.
    #[inline(always)]
    fn prefetch(&self, i: u16) {
        let p = self.0.as_ptr().wrapping_add(i as usize) as *const u8;
        #[cfg(target_arch = "x86_64")]
        // SAFETY: a hint.
        unsafe {
            std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(p as *const i8);
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: PRFM is a hint; it never faults or writes memory.
        unsafe {
            std::arch::asm!("prfm pldl1keep, [{0}]", in(reg) p, options(nostack, readonly, preserves_flags));
        }
        #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
        let _ = p;
    }

    /// The z1 offset of the rows of `l`.
    #[inline(always)]
    pub(crate) fn sum(&self, l: &List) -> [i32; H1] {
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        // SAFETY: AVX2 is enabled for the whole build.
        return unsafe { self.sum_avx2(l.rows()) };
        #[cfg(not(all(target_arch = "x86_64", target_feature = "avx2")))]
        self.sum_plain(l.rows())
    }

    /// Portable; the compiler vectorises it (tests: the reference).
    #[allow(dead_code)]
    fn sum_plain(&self, l: &[u16]) -> [i32; H1] {
        let mut a = [0i16; H1];
        for &i in l {
            for (p, (a, &v)) in a.iter_mut().zip(&self.0[i as usize].0).enumerate() {
                *a += if BIAS != 0 && p % 2 == 0 { v as u8 as i16 - BIAS as i16 } else { v as i16 };
            }
        }
        std::array::from_fn(|n| a[place(n)] as i32 * 127)
    }

    /// Two rows are added in bytes: |v| <= 63, so the odd bytes stay within +-126, and the even ones with their
    /// bias within 2..=254. Read as 16-bit words, `hi * 256 + lo`, the sums of all words and of all `hi` give both
    /// halves: up to 128 rows keep each within 16 bits.
    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    #[inline(always)]
    unsafe fn sum_avx2(&self, l: &[u16]) -> [i32; H1] {
        use std::arch::x86_64::*;
        assert!(l.len() % 8 == 0 && l.len() <= 128);
        // SAFETY: AVX2 per the caller; every index of a `List` is < ROWS, at most the table's length, and a row is
        // H1 >= 16 bytes, aligned to 16.
        unsafe {
            let row = |i: u16| self.0.as_ptr().add(i as usize) as *const __m256i;
            // H1 = 16: one row a load, in the low half.
            let add = |v: __m256i, i: u16| {
                if H1 == 32 { _mm256_add_epi8(v, _mm256_loadu_si256(row(i))) } else { _mm256_castsi128_si256(_mm_add_epi8(_mm256_castsi256_si128(v), _mm_load_si128(row(i) as *const __m128i))) }
            };
            let z = _mm256_setzero_si256();
            let (mut all, mut hi) = (z, z);
            let mut k = 0;
            while k < l.len() {
                for j in 0..4 {
                    let i = l.as_ptr().add(k + 2 * j);
                    let a = add(add(z, *i), *i.add(1));
                    all = _mm256_add_epi16(all, a);
                    hi = _mm256_add_epi16(hi, _mm256_srai_epi16::<8>(a));
                }
                k += 8;
            }
            let lo = _mm256_sub_epi16(_mm256_sub_epi16(all, _mm256_slli_epi16::<8>(hi)), _mm256_set1_epi16((l.len() * BIAS as usize) as i16));
            let mut out = [0i32; H1];
            let o = out.as_mut_ptr() as *mut __m256i;
            // * 127
            let wide = |v: __m128i| {
                let w = _mm256_cvtepi16_epi32(v);
                _mm256_sub_epi32(_mm256_slli_epi32::<7>(w), w)
            };
            _mm256_storeu_si256(o, wide(_mm256_castsi256_si128(lo)));
            if H1 == 32 {
                _mm256_storeu_si256(o.add(1), wide(_mm256_extracti128_si256::<1>(lo)));
                _mm256_storeu_si256(o.add(2), wide(_mm256_castsi256_si128(hi)));
                _mm256_storeu_si256(o.add(3), wide(_mm256_extracti128_si256::<1>(hi)));
            } else {
                _mm256_storeu_si256(o.add(1), wide(_mm256_castsi256_si128(hi)));
            }
            out
        }
    }
}

const NOT_A: u64 = !0x0101_0101_0101_0101;
const NOT_H: u64 = !0x8080_8080_8080_8080;

/// Squares the pawns of each colour attack.
#[inline(always)]
fn pawn_hits(b: &BoardBB) -> [u64; 2] {
    let (w, l) = (b.pieces[0][0], b.pieces[1][0]);
    [(w << 7) & NOT_H | (w << 9) & NOT_A, (l >> 9) & NOT_H | (l >> 7) & NOT_A]
}

/// The 8 neighbours of the king on `k` that `m` holds, in square order seen from the side to move (`black`: turned
/// upside down). Squares off the board count as 0.
#[inline(always)]
fn ring(m: u64, k: usize, black: bool) -> usize {
    // The king to square 9: the neighbours lie on 0 1 2, 8 10, 16 17 18.
    let x = (m & king_attacks(k)).rotate_right((k as u32).wrapping_sub(9) & 63);
    let (lo, mid, up) = (x as usize & 7, (x >> 8 & 1 | x >> 9 & 2) as usize, (x >> 16) as usize & 7);
    let (lo, up) = if black { (up, lo) } else { (lo, up) };
    lo | mid << 3 | up << 5
}

/// The state bits of all squares, as 8 boards (the bits of `state`), and the squares with a row.
#[inline(always)]
fn states(b: &BoardBB, h: &Maps, qk: &[u64; 2]) -> ([u64; 8], u64) {
    let (o0, o1) = (b.occ[0], b.occ[1]);
    // Attacks on the pieces of both colours, by the other side and by their own.
    let (enemy, own) = (|a: u64, b: u64| b & o0 | a & o1, |a: u64, b: u64| a & o0 | b & o1);
    // `minor` and `rook` include the cheaper ones.
    let (p, m, r) = (enemy(h[0].pawn, h[1].pawn), enemy(h[0].minor, h[1].minor), enemy(h[0].rook, h[1].rook));
    let q = enemy(qk[0], qk[1]);
    let (dp, da) = (own(h[0].pawn, h[1].pawn), own(h[0].all, h[1].all));
    let kind = |k: usize| b.pieces[0][k] | b.pieces[1][k];
    let rooks = kind(3);
    let any = r | q;
    (
        [p | r & !m, r & !p, q & !r, dp, da & !dp, kind(1) | rooks, kind(2) | rooks, kind(4)],
        (o0 | o1) & !kind(5) & (any | !da),
    )
}

/// The rows of a position and its attack maps: portable, except that AVX2 builds work out a slider's lines in one
/// vector and turn the state boards into bytes with vectors.
fn list_plain(b: &BoardBB, black: bool, rows: &Rows, l: &mut List, out: &mut Maps) {
    let occ = b.occ[0] | b.occ[1];
    let ph = pawn_hits(b);
    // Per colour, squares that do not count for mobility.
    let bar = [b.occ[0] | ph[1], b.occ[1] | ph[0]];
    let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
    let flip = black as usize;
    assert!(occ.count_ones() <= 32);
    let mut n = 0;
    let mut put = |i: usize| {
        debug_assert!(i < ROWS && n < 96);
        // SAFETY: at most two rows per piece, and at most 32 pieces.
        unsafe { *l.idx.get_unchecked_mut(n) = std::mem::MaybeUninit::new(i as u16) };
        n += 1;
        rows.prefetch(i as u16);
    };
    // Plain loops: blank pieces for a fixed number of steps, and a branchless compression of the state rows, took
    // away badly predicted branches but were 1-2% slower in all on Ice Lake and Broadwell.
    // Per colour and kind: attacks of knights, bishops, rooks, queens.
    let mut hit = [0u64; 8];
    let (queens, mut x) = (both(4), both(1));
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let c = (b.occ[1] >> s & 1) as usize;
        let a = knight_attacks(s);
        hit[c * 4] |= a;
        put(MOB + (c ^ flip) * 128 + (a & !bar[c]).count_ones() as usize);
    }
    let (diag, ortho) = (both(2) | queens, both(3) | queens);
    x = diag | ortho;
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let c = (b.occ[1] >> s & 1) as usize;
        let k = (diag >> s & 1 | (ortho >> s & 1) << 1) as usize;
        #[cfg(target_feature = "avx2")]
        let a = crate::bitboard::slider_attacks(s, k, occ);
        #[cfg(not(target_feature = "avx2"))]
        let a = match k {
            1 => bishop_attacks(s, occ),
            2 => rook_attacks(s, occ),
            _ => bishop_attacks(s, occ) | rook_attacks(s, occ),
        };
        hit[c * 4 + k] |= a;
        put(MOB + (c ^ flip) * 128 + k * 32 + (a & !bar[c]).count_ones() as usize);
    }
    let (maps, no_king, qk) = maps(b, ph, std::array::from_fn(|c| [hit[c * 4] | hit[c * 4 + 1], hit[c * 4 + 2], hit[c * 4 + 3]]), out);
    for c in 0..2 {
        // Without a king (tests): no row.
        if b.pieces[c][5] != 0 {
            let k = b.pieces[c][5].trailing_zeros() as usize;
            let (att, base) = (maps[1 - c].all, KING + (c ^ flip) * 512);
            put(base + ring(att, k, black));
            put(base + 256 + ring(att & !no_king[c], k, black));
        }
    }
    let (p, on) = states(b, &maps, &qk);
    let bytes = bytes_of(&p);
    let mut x = on;
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        let c = (b.occ[1] >> s & 1) as usize ^ flip;
        put((bytes[s] as usize) << 7 | c << 6 | s ^ (flip * 56));
    }
    l.end(n);
}

/// From the attacks per colour (`hit`: minors, rooks, queens): the maps, all but the king's, queens' and king's.
/// The maps are also written to `out`, field by field: a copy in one piece would wait for these stores.
#[inline(always)]
fn maps(b: &BoardBB, ph: [u64; 2], hit: [[u64; 3]; 2], out: &mut Maps) -> (Maps, [u64; 2], [u64; 2]) {
    let mut side = |c: usize| {
        let king = if b.pieces[c][5] == 0 { 0 } else { king_attacks(b.pieces[c][5].trailing_zeros() as usize) };
        let minor = ph[c] | hit[c][0];
        let rook = minor | hit[c][1];
        let no_king = rook | hit[c][2];
        let o = &mut out[c];
        (o.pawn, o.minor, o.rook, o.all) = (ph[c], minor, rook, no_king | king);
        (ThreatMaps { pawn: ph[c], minor, rook, all: no_king | king }, no_king, hit[c][2] | king)
    };
    let (w, l) = (side(0), side(1));
    ([w.0, l.0], [w.1, l.1], [w.2, l.2])
}

/// Byte `s` of the result holds bit `s` of each board: bit `i` from `p[i]`.
#[inline(always)]
fn bytes_of(p: &[u64; 8]) -> [u8; 64] {
    #[repr(C, align(32))]
    struct Out([u64; 8]);
    let mut out = Out([0; 8]);
    #[cfg(not(target_feature = "avx2"))]
    for (r, o) in out.0.iter_mut().enumerate() {
        // The boards' bytes for one rank, turned over their diagonal.
        let mut x = p.iter().enumerate().fold(0u64, |x, (i, b)| x | (b >> (8 * r) & 0xff) << (8 * i));
        for (s, m) in [(7, 0x00AA_00AA_00AA_00AAu64), (14, 0x0000_CCCC_0000_CCCC), (28, 0x0000_0000_F0F0_F0F0)] {
            let t = (x ^ x >> s) & m;
            x ^= t ^ t << s;
        }
        *o = x.to_le();
    }
    #[cfg(target_feature = "avx2")]
    // SAFETY: AVX2 is enabled for the whole build; aligned stores into `out`.
    unsafe {
        use std::arch::x86_64::*;
        let load = |i: usize| {
            // Each lane: bytes of two boards side by side, by rank ...
            let v = _mm256_shuffle_epi8(_mm256_set_epi64x(p[i + 3] as i64, p[i + 2] as i64, p[i + 1] as i64, p[i] as i64), _mm256_setr_epi8(0, 8, 1, 9, 2, 10, 3, 11, 4, 12, 5, 13, 6, 14, 7, 15, 0, 8, 1, 9, 2, 10, 3, 11, 4, 12, 5, 13, 6, 14, 7, 15));
            // ... then of all four: ranks 1-4 in the low lane, 5-8 in the high one.
            _mm256_shuffle_epi8(_mm256_permute4x64_epi64::<0b11_01_10_00>(v), _mm256_setr_epi8(0, 1, 8, 9, 2, 3, 10, 11, 4, 5, 12, 13, 6, 7, 14, 15, 0, 1, 8, 9, 2, 3, 10, 11, 4, 5, 12, 13, 6, 7, 14, 15))
        };
        let (a, b) = (load(0), load(4));
        // Ranks 1 2 5 6 and 3 4 7 8.
        let (u, v) = (_mm256_unpacklo_epi32(a, b), _mm256_unpackhi_epi32(a, b));
        for (i, mut x) in [_mm256_permute2x128_si256::<0x20>(u, v), _mm256_permute2x128_si256::<0x31>(u, v)].into_iter().enumerate() {
            macro_rules! turn {
                ($s:literal, $m:literal) => {
                    let t = _mm256_and_si256(_mm256_xor_si256(x, _mm256_srli_epi64::<$s>(x)), _mm256_set1_epi64x($m));
                    x = _mm256_xor_si256(x, _mm256_xor_si256(t, _mm256_slli_epi64::<$s>(t)));
                };
            }
            turn!(7, 0x00AA_00AA_00AA_00AA);
            turn!(14, 0x0000_CCCC_0000_CCCC);
            turn!(28, 0x0000_0000_F0F0_F0F0);
            _mm256_store_si256((out.0.as_mut_ptr() as *mut __m256i).add(i), x);
        }
    }
    // SAFETY: same size, any bytes are valid.
    unsafe { std::mem::transmute(out.0) }
}

/// Fills `l` with the rows of a position (`black`: Black is to move) and starts loading them; `out` gets the
/// attack maps of both colours.
#[inline(always)]
pub(crate) fn list(b: &BoardBB, black: bool, rows: &Rows, l: &mut List, out: &mut Maps) {
    #[cfg(target_arch = "x86_64")]
    if avx512::enabled() {
        // SAFETY: the CPU features were checked.
        return unsafe { avx512::list(b, black, rows, l, out) };
    }
    list_plain(b, black, rows, l, out)
}

#[cfg(target_arch = "x86_64")]
mod avx512 {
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
                && is_x86_feature_detected!("avx512vpopcntdq")
                && is_x86_feature_detected!("avx512bitalg")
                && is_x86_feature_detected!("gfni")
                && is_x86_feature_detected!("bmi2")
                && is_x86_feature_detected!("popcnt")
                && crate::env_var("WIDE_PLAIN").is_err()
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

    /// `list_plain`, eight pieces at a time.
    #[target_feature(enable = "avx2,avx512f,avx512bw,avx512vl,avx512dq,avx512vbmi,avx512vbmi2,avx512vpopcntdq,avx512bitalg,gfni,bmi1,bmi2,popcnt,lzcnt")]
    pub(super) unsafe fn list(b: &BoardBB, black: bool, rows: &Rows, l: &mut List, out: &mut Maps) {
        let both = |k: usize| b.pieces[0][k] | b.pieces[1][k];
        let (knights, bishops, rooks, queens) = (both(1), both(2), both(3), both(4));
        let all = knights | bishops | rooks | queens;
        let n = all.count_ones();
        // (Boards without a king: tests.)
        if n > 16 || b.pieces[0][5] == 0 || b.pieces[1][5] == 0 {
            crate::cold_path();
            return list_plain(b, black, rows, l, out);
        }
        let ph = pawn_hits(b);
        let occ = b.occ[0] | b.occ[1];
        let flip = black as u64;
        // Bit i: about the i-th of these pieces in square order.
        let of = |m: u64| _pext_u64(m, all) as u32;
        let (kn, kd, ko) = (of(knights), of(bishops | queens), of(rooks | queens));
        let (kl, kq) = (of(b.occ[1]), of(queens));
        let mut hit = [[0u64; 3]; 2];
        // SAFETY: the features are enabled; the tables are 64-byte aligned; the list has room for 4 + 16 + 32 entries.
        unsafe {
            let load = |p: *const u8| _mm512_load_si512(p as *const __m512i);
            let squares = _mm512_castsi512_si128(_mm512_maskz_compress_epi8(all, load(SQ.0.as_ptr())));
            let ranks = load(RANKS.0.as_ptr());
            let set = |x: u64| _mm512_set1_epi64(x as i64);
            // Mirrors every rank: bit i of each byte to bit 7 - i.
            let mirror = |v| _mm512_gf2p8affine_epi64_epi8::<0>(v, _mm512_set1_epi64(0x8040_2010_0804_0201u64 as i64));
            let one = set(1);
            let idx = l.idx.as_mut_ptr() as *mut u16;
            let mut batch = |sq8: __m128i, at: u32| {
                let (kn, kd, ko, kl) = ((kn >> at) as u8, (kd >> at) as u8, (ko >> at) as u8, (kl >> at) as u8);
                let sq = _mm512_cvtepu8_epi64(sq8);
                let (f, r) = (_mm512_and_si512(sq, set(7)), _mm512_srli_epi64::<3>(sq));
                let bit = _mm512_sllv_epi64(one, sq);
                let free = _mm512_andnot_si512(bit, set(occ));
                // As `bitboard::along`: taking the piece's bit from the blockers changes the squares up to the first
                // one; with the squares of the line in reverse order the same finds those below.
                macro_rules! along {
                    ($line:expr, $rev:expr) => {{
                        let x = _mm512_and_si512(free, $line);
                        let up = _mm512_sub_epi64(x, bit);
                        let down = $rev(_mm512_sub_epi64($rev(x), $rev(bit)));
                        // (up ^ down) & line
                        _mm512_ternarylogic_epi64::<0b0010_1000>(up, down, $line)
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
                // Mobility rows; a lane without a piece reads row 0.
                let bar = _mm512_mask_blend_epi64(kl, set(b.occ[0] | ph[1]), set(b.occ[1] | ph[0]));
                let count = _mm512_popcnt_epi64(_mm512_andnot_si512(bar, a));
                let here = kn | kd | ko;
                let i = _mm512_maskz_or_epi64(here, count, set(MOB as u64));
                let i = _mm512_mask_or_epi64(i, kd, i, set(32));
                let i = _mm512_mask_or_epi64(i, ko, i, set(64));
                let i = _mm512_mask_or_epi64(i, (kl ^ (flip as u8).wrapping_neg()) & here, i, set(128));
                _mm_storeu_si128(idx.add(4 + at as usize) as *mut __m128i, _mm512_cvtepi64_epi16(i));
                // Byte s: which of the eight attack square s. Then one test per colour and kind.
                let who = _mm512_gf2p8affine_epi64_epi8::<0>(_mm512_set1_epi64(0x8040_2010_0804_0201u64 as i64), _mm512_permutexvar_epi8(load(TURN.0.as_ptr()), a));
                let q = (kq >> at) as u8;
                let on = |k: u8| _mm512_test_epi8_mask(who, _mm512_set1_epi8(k as i8));
                for (h, m) in hit.iter_mut().zip([!kl, kl]) {
                    h[0] |= on((kn | kd & !q) & m);
                    h[1] |= on(ko & !q & m);
                    h[2] |= on(q & m);
                }
            };
            batch(squares, 0);
            if n > 8 {
                batch(_mm_srli_si128::<8>(squares), 8);
            }
            let (maps, no_king, qk) = maps(b, ph, hit, out);

            // The kings' rows first: for each of four boards the eight bits around a king.
            let k = [b.pieces[0][5].trailing_zeros(), b.pieces[1][5].trailing_zeros()];
            let near = [king_attacks(k[0] as usize), king_attacks(k[1] as usize)];
            let (a0, a1) = (maps[1].all & near[0], maps[0].all & near[1]);
            let boards = _mm256_set_epi64x((a1 & !no_king[1]) as i64, a1 as i64, (a0 & !no_king[0]) as i64, a0 as i64);
            // `ring`'s order.
            let around = _mm256_set1_epi64x(if black { i64::from_le_bytes([7, 8, 9, 255, 1, 247, 248, 249]) } else { i64::from_le_bytes([247, 248, 249, 255, 1, 7, 8, 9]) });
            let at = _mm256_add_epi8(_mm256_inserti128_si256::<1>(_mm256_set1_epi8(k[0] as i8), _mm_set1_epi8(k[1] as i8)), around);
            let rings = _mm_cvtepu8_epi16(_mm_cvtsi32_si128(_mm256_bitshuffle_epi64_mask(boards, at) as i32));
            let base = if black { 0x0100_0000_0300_0200u64 } else { 0x0300_0200_0100_0000 } | 0x8000_8000_8000_8000;
            _mm_storel_epi64(idx as *mut __m128i, _mm_or_si128(rings, _mm_cvtsi64_si128(base as i64)));

            // A byte per square: its piece's state, from the dearest attacker to the cheapest (`minor` and `rook`
            // include the cheaper ones).
            let (o0, o1) = (b.occ[0], b.occ[1]);
            let enemy = |f: fn(&ThreatMaps) -> u64| f(&maps[1]) & o0 | f(&maps[0]) & o1;
            let own = |f: fn(&ThreatMaps) -> u64| f(&maps[0]) & o0 | f(&maps[1]) & o1;
            let byte = |x: u8| _mm512_set1_epi8(x as i8);
            let (er, eq, da) = (enemy(|m| m.rook), qk[1] & o0 | qk[0] & o1, own(|m| m.all));
            let v = _mm512_maskz_mov_epi8(eq, byte(4));
            let v = _mm512_mask_mov_epi8(v, er, byte(3));
            let v = _mm512_mask_mov_epi8(v, enemy(|m| m.minor), byte(2));
            let v = _mm512_mask_mov_epi8(v, enemy(|m| m.pawn), byte(1));
            let d = _mm512_mask_mov_epi8(_mm512_maskz_mov_epi8(da, byte(2 << 3)), own(|m| m.pawn), byte(1 << 3));
            // Added bits, as there is no masked `or` of bytes: the piece's kind.
            let v = _mm512_or_si512(v, d);
            let v = _mm512_mask_add_epi8(v, knights | rooks, v, byte(1 << 5));
            let v = _mm512_mask_add_epi8(v, bishops | rooks, v, byte(2 << 5));
            let v = _mm512_mask_add_epi8(v, queens, v, byte(4 << 5));
            let on = (o0 | o1) & !(b.pieces[0][5] | b.pieces[1][5]) & (er | eq | !da);
            let sq = _mm512_xor_si512(load(SQ.0.as_ptr()), byte(flip as u8 * 56));
            let sq = _mm512_mask_add_epi8(sq, b.occ[1 - flip as usize], sq, byte(64));
            let pack = |v| _mm512_cvtepu8_epi16(_mm512_castsi512_si256(_mm512_maskz_compress_epi8(on, v)));
            let i = _mm512_or_si512(_mm512_slli_epi16::<7>(pack(v)), pack(sq));
            // Right behind the pieces' rows; at most 30 of the 32 lanes hold a piece, the others read row 0.
            let m = 4 + n as usize;
            _mm512_storeu_si512(idx.add(m) as *mut __m512i, i);
            l.n = m + on.count_ones() as usize;
            if l.n > 32 {
                l.end(l.n);
            }
            for &i in l.rows() {
                rows.prefetch(i);
            }
        }
    }
}

#[cfg(test)]
mod walk {
    use crate::nnue::{Active, Network, NnueState};
    use crate::Board;
    use std::sync::Arc;

    /// Random walks that evaluate at random plies (so by updates over several plies), with undos: `FEN | cp` lines to RUSTDUCK_DUMP_OUT.
    #[test]
    #[ignore]
    fn wide_walk_dump() {
        let net = Arc::new(Network::embedded());
        let mut seed = 77u64;
        let mut out = String::new();
        let mut starts: Vec<String> = crate::uci::BENCH_FENS.iter().map(|s| s.to_string()).collect();
        for f in ["4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 w - - 0 1", "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 b - - 0 1", "4k3/8/8/8/8/8/8/4K3 w - - 0 1", "8/2k5/8/8/3K4/8/8/8 b - - 0 1",
            "k7/8/8/3pP3/8/8/8/7K w - d6 0 1", "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ w - - 0 1", "qqqqk3/qqqq4/8/8/8/8/4QQQQ/3KQQQQ b - - 0 1",
            "rnbqkb1r/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3", "4k3/P7/8/8/8/8/p7/4K3 w - - 0 1", "nnnnk3/nnnn4/8/8/8/8/4NNNN/3KNNNN w - - 0 1", "k1rrrrrr/1rrr4/8/8/8/8/4RRR1/RRRRRR1K w - - 0 1"] {
            starts.push(f.into());
        }
        let mut moves = Vec::new();
        let (mut n, mut checks) = (0, 0);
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
                        checks += board.is_in_check(board.side_to_move) as u32;
                    }
                    if !undo.is_empty() && crate::tt::splitmix64(&mut seed) % 7 == 0 {
                        let (m, u) = undo.pop().unwrap(); board.undo_move(m, u);
                        continue;
                    }
                    board.generate_legal_moves(false, &mut moves);
                    if moves.is_empty() {
                        break;
                    }
                    let mv = moves[(crate::tt::splitmix64(&mut seed) % moves.len() as u64) as usize];
                    let u = board.make_move(mv); undo.push((mv, u));
                }
            }
        }
        eprintln!("walk: {n} positions, {checks} in check");
        std::fs::write(crate::env_var("DUMP_OUT").unwrap(), out).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Board;

    /// The rows of the trainer's file a position reads, worked out piece by piece from its definition.
    fn slow(b: &BoardBB, black: bool) -> Vec<usize> {
        let mut at = [None; 64];
        for c in 0..2 {
            for k in 0..6 {
                for s in 0..64 {
                    if b.pieces[c][k] >> s & 1 == 1 {
                        at[if black { s ^ 56 } else { s }] = Some((c ^ black as usize, k));
                    }
                }
            }
        }
        // Does the piece on s attack t? By walking.
        let hits = |s: usize, t: usize| {
            let Some((c, k)) = at[s] else { return false };
            let (df, dr) = ((t % 8) as i32 - (s % 8) as i32, (t / 8) as i32 - (s / 8) as i32);
            let (af, ar) = (df.abs(), dr.abs());
            match k {
                0 => af == 1 && dr == if c == 0 { 1 } else { -1 },
                1 => af * ar == 2,
                5 => af.max(ar) == 1,
                _ => {
                    let ok = (k != 3 && af == ar) || (k != 2 && (af == 0 || ar == 0));
                    s != t && ok && (1..af.max(ar)).all(|i| at[(s as i32 + i * (df.signum() + 8 * dr.signum())) as usize].is_none())
                }
            }
        };
        let by = |t: usize, c: usize| -> Vec<usize> { (0..64).filter(|&s| at[s].is_some_and(|p| p.0 == c) && hits(s, t)).map(|s| at[s].unwrap().1).collect() };
        let mut v = vec![];
        for s in 0..64 {
            let Some((c, k)) = at[s] else { continue };
            if k == 5 {
                let (mut p, mut q) = (0, 0);
                for (i, d) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)].iter().enumerate() {
                    let (f, r) = ((s % 8) as i32 + d.0, (s / 8) as i32 + d.1);
                    if (0..8).contains(&f) && (0..8).contains(&r) {
                        let t = (r * 8 + f) as usize;
                        if !by(t, 1 - c).is_empty() {
                            p |= 1 << i;
                            if by(t, c).iter().all(|&k| k == 5) {
                                q |= 1 << i;
                            }
                        }
                    }
                }
                v.extend([FILE_KING + c * 512 + p, FILE_KING + c * 512 + 256 + q]);
                continue;
            }
            let a = by(s, 1 - c).into_iter().map(|k| [1, 2, 2, 3, 4, 4][k]).min().unwrap_or(0);
            let own = by(s, c);
            let d = if own.contains(&0) { 1 } else if own.is_empty() { 0 } else { 2 };
            if a > 0 || d == 0 {
                v.push((a * 3 + d) * 768 + c * 384 + k * 64 + s);
            }
            if k > 0 {
                let n = (0..64).filter(|&t| hits(s, t) && at[t].is_none_or(|p| p.0 != c) && !by(t, 1 - c).contains(&0)).count();
                v.push(FILE_MOB + c * 128 + (k - 1) * 32 + n);
            }
        }
        v.sort();
        v
    }

    fn file_rows(l: &List) -> Vec<usize> {
        assert!(l.rows()[l.n..].iter().all(|&i| i == 0));
        let mut v: Vec<usize> = l
            .rows()
            .iter()
            .map(|&i| i as usize)
            .filter(|&i| i != 0)
            .map(|i| {
                if i >= KING {
                    return FILE_KING + i - KING;
                }
                let state = i >> 7;
                ((state & 7) * 3 + (state >> 3 & 3)) * 768 + (i >> 6 & 1) * 384 + (state >> 5) * 64 + (i & 63)
            })
            .collect();
        v.sort();
        v
    }

    /// A table for `list` to prefetch from.
    fn zeros() -> &'static Rows {
        static R: std::sync::OnceLock<Rows> = std::sync::OnceLock::new();
        R.get_or_init(|| Rows::from_bytes(&vec![0; BYTES]).unwrap())
    }

    fn check(b: &BoardBB) {
        for black in [false, true] {
            let want = slow(b, black);
            let mut l = List::new();
            let mut maps = NO_MAPS;
            list_plain(b, black, zeros(), &mut l, &mut maps);
            assert_eq!(file_rows(&l), want);
            #[cfg(target_arch = "x86_64")]
            if avx512::enabled() {
                let mut l = List::new();
                // SAFETY: the CPU features were checked.
                let mut m = NO_MAPS;
                unsafe { avx512::list(b, black, zeros(), &mut l, &mut m) };
                assert_eq!(file_rows(&l), want, "avx512");
                assert_eq!(m, maps);
            }
        }
    }

    fn boards(n: usize, seed: u64, mut f: impl FnMut(&BoardBB)) {
        let mut x = seed;
        let mut rnd = |n: u64| crate::tt::splitmix64(&mut x) % n;
        for i in 0..n {
            let mut at: [Option<(usize, usize)>; 64] = [None; 64];
            for c in 0..2 {
                while !at.contains(&Some((c, 5))) {
                    let s = rnd(64) as usize;
                    if at[s].is_none() {
                        at[s] = Some((c, 5));
                    }
                }
            }
            // Every other board has the piece mix of a game, the rest up to 30 pieces of any kind.
            for _ in 0..rnd(31) {
                let (s, k) = (rnd(64) as usize, if i % 2 == 0 { rnd(5) } else { [0, 0, 0, 0, 0, 1, 2, 3, 3, 4][rnd(10) as usize] } as usize);
                if at[s].is_none() && (k > 0 || (8..56).contains(&s)) {
                    at[s] = Some((rnd(2) as usize, k));
                }
            }
            let mut b = BoardBB::default();
            for s in 0..64 {
                if let Some((c, k)) = at[s] {
                    b.pieces[c][k] |= 1 << s;
                    b.occ[c] |= 1 << s;
                }
            }
            f(&b);
        }
    }

    #[test]
    fn rows_match_a_slow_version() {
        boards(4000, 5, check);
        for fen in crate::uci::BENCH_FENS {
            let mut b = Board::new();
            b.set_fen(fen);
            check(&b.bb);
        }
    }

    #[test]
    fn maps_match_the_searchs() {
        for fen in crate::uci::BENCH_FENS {
            let mut b = Board::new();
            b.set_fen(fen);
            let mut m = NO_MAPS;
            list(&b.bb, false, zeros(), &mut List::new(), &mut m);
            for (c, m) in [crate::Color::White, crate::Color::Black].into_iter().zip(m) {
                assert_eq!(m, crate::movegen::threat_maps(&b, c));
            }
        }
    }

    #[test]
    fn sums_are_exact() {
        let mut x = 9u64;
        for extreme in [false, true] {
            let mut file = vec![0i16; (BEFORE + FILE_ROWS) * H1];
            for v in &mut file[BEFORE * H1..] {
                let r = crate::tt::splitmix64(&mut x);
                *v = if extreme { [-63, 63][(r % 2) as usize] } else { (r % 127) as i16 - 63 } * 128;
            }
            let rows = Rows::from_bytes(&file.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
            boards(500, 11, |b| {
                let mut l = List::new();
                list(b, false, zeros(), &mut l, &mut NO_MAPS.clone());
                let want: [i32; H1] = std::array::from_fn(|n| slow(b, false).iter().map(|&r| (file[(BEFORE + r) * H1 + n] as f64 / 8192.0 * (65025.0 / 512.0 * 64.0)).round() as i32).sum());
                assert_eq!(rows.sum(&l), want);
                assert_eq!(rows.sum_plain(l.rows()), want);
            });
        }
        // The longest list there can be, all of one sign.
        let mut l = List::new();
        l.idx.fill(std::mem::MaybeUninit::new(MOB as u16));
        l.n = 128;
        for v in [-63i16, 63] {
            let file = vec![v * 128; FILE_ROWS * H1];
            let b: Vec<u8> = std::iter::repeat(0i16).take(BEFORE * H1).chain(file).flat_map(|v| v.to_le_bytes()).collect();
            assert_eq!(Rows::from_bytes(&b).unwrap().sum(&l), [v as i32 * 127 * 128; H1]);
        }
    }
}
