//! Plain extra lanes (nets trained with `--tree lanes --tree-width 128 --tree-into head`, docs/lanes.md): 128 small
//! products a side that go straight into the head.
//!
//! For each side, with the men as it sees them (its own first rank at the bottom, mirrored with its king, own men
//! first; no king buckets): `s` = a bias plus one row of 256 numbers for every man. The 128 codes are
//! `clip(s[i], -1, 1) * clip(1/2 + s[128 + i], 0, 1)`, and what they add to the 16 sums of the head's first layer is
//! `Σ U[bucket][side][i] * code[i]` over both sides (side 0 = to move).
//!
//! Everything is in 16 bits: sums at 512 (so a sum holds -64 to 64), codes at 8192, `U` at 8192, and the sum of
//! products in 32 bits.
//!
//! The sums of both sides are kept for every ply beside its accumulator and worked out from the same change of men
//! (`NnueState`'s record of the move), when an evaluation needs them. Only a king that crosses the middle changes the
//! rows of the men that stayed: that side then starts from the last sums it had with its king there (`Cache`), which
//! remember their bitboards.
//!
//! The tables are a block at the very end of the net file (`scripts/lanes_pack.py` appends it), little-endian:
//! `RDLN`, a version byte (1), a zero byte, the codes as u16 (128), four zero bytes, the Adler-32 of the data as u32;
//! then the bias (256), the rows (768 of 256) and `U` (bucket, side, code, 16), all i16. A build whose embedded net has
//! no such block has none of this (`ON`).

use crate::hugemem::HugeBuf;
use crate::nnue::BUCKETS;

/// Codes a side: 128, or 64 in a build with `LANES_C=64` (set to anything; to time the narrower form, `lanes_pack.py --width 64`).
pub(crate) const C: usize = if option_env!("LANES_C").is_some() { 64 } else { 128 };
/// Sums a side: a code is the product of two.
const SUMS: usize = 2 * C;
const MEN: usize = 768;
/// The head's first layer.
const OUT: usize = 16;
const _: () = assert!(OUT == crate::nnue::head::H1);
/// Scales: a sum, a code (`a * g` at 512 each, divided by 32) and `U`.
const ONE: i16 = 512;
const CODE: f32 = 8192.0;
const U: f32 = 8192.0;

const MAGIC: [u8; 4] = *b"RDLN";
const HEADER: usize = 16;
pub(crate) const BYTES: usize = HEADER + 2 * (SUMS + MEN * SUMS + BUCKETS * 2 * C * OUT);

/// A net file without the block of lanes at its end, and the block, if there is one.
pub(crate) const fn split(b: &[u8]) -> (&[u8], Option<&[u8]>) {
    if b.len() >= BYTES {
        let (rest, block) = b.split_at(b.len() - BYTES);
        if block[0] == MAGIC[0] && block[1] == MAGIC[1] && block[2] == MAGIC[2] && block[3] == MAGIC[3] {
            return (rest, Some(block));
        }
    }
    (b, None)
}

/// The embedded block: at the end of `net/nnue.bin` or of `net/rel.bin`; empty for none.
pub(crate) const EMBEDDED: &[u8] = match split(include_bytes!("../net/rel.bin")).1 {
    Some(b) => b,
    None => match split(crate::EMBEDDED_NET_FILE).1 {
        Some(b) => b,
        None => &[],
    },
};
/// Whether this build knows lanes (tests always do).
pub(crate) const ON: bool = !EMBEDDED.is_empty() || cfg!(test);

/// One side's sums.
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub(crate) struct Sums([i16; SUMS]);

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Codes([i16; C]);

/// `U` of one bucket and side, in the order of the kernel (`at`).
#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Into([i16; C * OUT]);

/// Where `U[code][k]` is: x86 multiplies two codes at a time (`pmaddwd`), so their weights are side by side.
const fn at(code: usize, k: usize) -> usize {
    if cfg!(target_arch = "x86_64") {
        code / 2 * (2 * OUT) + 2 * k + code % 2
    } else {
        code * OUT + k
    }
}

/// The tables of a net.
#[derive(Clone)]
pub(crate) struct Lanes {
    bias: Sums,
    rows: HugeBuf<Sums>,
    /// `[bucket * 2 + side]`.
    head: HugeBuf<Into>,
}

impl Lanes {
    pub(crate) fn from_bytes(b: &[u8]) -> Result<Self, String> {
        if b.len() != BYTES || split(b).1.is_none() || b[4] != 1 || b[5] != 0 || u16::from_le_bytes([b[6], b[7]]) as usize != C {
            return Err("lanes: bad header".into());
        }
        let data = &b[HEADER..];
        if crate::rel::adler32([data, &[]]) != u32::from_le_bytes(b[12..16].try_into().unwrap()) {
            return Err("lanes: checksum".into());
        }
        let mut words = data.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]));
        let mut bias = Sums([0; SUMS]);
        bias.0.iter_mut().for_each(|x| *x = words.next().unwrap());
        // SAFETY (both): all-zero is valid.
        let mut rows = unsafe { crate::nnue::head::hot_table::<Sums>(MEN) };
        let mut head = unsafe { crate::nnue::head::hot_table::<Into>(BUCKETS * 2) };
        for r in rows.iter_mut().take(MEN) {
            r.0.iter_mut().for_each(|x| *x = words.next().unwrap());
        }
        for h in head.iter_mut().take(BUCKETS * 2) {
            for code in 0..C {
                for k in 0..OUT {
                    h.0[at(code, k)] = words.next().unwrap();
                }
            }
        }
        // No sum of 32 men may leave 16 bits.
        for i in 0..SUMS {
            let mut all: Vec<i32> = rows.iter().map(|r| (r.0[i] as i32).abs()).collect();
            all.sort_unstable_by(|a, b| b.cmp(a));
            if all[..32].iter().sum::<i32>() + (bias.0[i] as i32).abs() > i16::MAX as i32 {
                return Err(format!("lanes: sum {i} can leave 16 bits"));
            }
        }
        // Nor the sum of products 32.
        for b in 0..BUCKETS {
            for k in 0..OUT {
                let all: i64 = (0..2).flat_map(|p| (0..C).map(move |c| (p, c))).map(|(p, c)| (head[2 * b + p].0[at(c, k)] as i64).abs()).sum();
                if all * CODE as i64 > i32::MAX as i64 {
                    return Err(format!("lanes: bucket {b}, output {k} can leave 32 bits"));
                }
            }
        }
        Ok(Lanes { bias, rows, head })
    }
}

impl Lanes {
    /// One side's sums after a move: `src`, plus the rows of the men in places 0 and 3 of `feats`, less those in places
    /// 1 and 2. `feats`, `n`: that side's half of the record of the move (`nnue::Delta`), four 16-bit numbers of a man
    /// as the side sees him, before the mirroring `flip`.
    #[inline(always)]
    pub(crate) fn step(&self, src: &Sums, dst: &mut Sums, feats: u64, n: usize, flip: usize) {
        let row = |i: usize| &self.rows[(feats >> (16 * i)) as usize & 0xffff ^ flip];
        match n {
            2 => fused(dst, src, [row(0)], [row(1)]),
            3 => fused(dst, src, [row(0)], [row(1), row(2)]),
            4 => fused(dst, src, [row(0), row(3)], [row(1), row(2)]),
            _ => unreachable!("a move changes 2 to 4 places"),
        }
    }

    /// Start loading the rows `step` will read. A hint.
    #[inline]
    pub(crate) fn prefetch(&self, feats: u64, n: usize, flip: usize) {
        // For timing only: `LANES_NOFETCH=1` leaves the requests out.
        if option_env!("LANES_NOFETCH").is_some() {
            return;
        }
        for i in 0..n {
            let p = self.rows.as_ptr().wrapping_add((feats >> (16 * i)) as usize & 0xffff ^ flip) as *const u8;
            for line in 0..std::mem::size_of::<Sums>() / 64 {
                let p = p.wrapping_add(64 * line);
                // SAFETY: prefetches are hints that never fault or write memory.
                unsafe {
                    #[cfg(target_arch = "aarch64")]
                    std::arch::asm!("prfm pldl1keep, [{0}]", in(reg) p, options(nostack, readonly, preserves_flags));
                    #[cfg(target_arch = "x86_64")]
                    std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(p as *const i8);
                }
                #[cfg(not(any(target_arch = "aarch64", target_arch = "x86_64")))]
                let _ = p;
            }
        }
    }

    /// What the lanes add to the head's 16 sums, in the steps of its first layer (1 / `Z1_DIV`): `sums` of white's and
    /// black's side, `stm` to move, output bucket `bucket`.
    #[inline(always)]
    pub(crate) fn head(&self, sums: &[Sums; 2], stm: usize, bucket: usize) -> [i32; OUT] {
        if PART == Some("rows") {
            std::hint::black_box(sums);
            return [0; OUT];
        }
        let mut codes = [Codes([0; C]); 2];
        for (side, codes) in codes.iter_mut().enumerate() {
            kernels::codes(&sums[stm ^ side], codes);
        }
        if PART == Some("codes") {
            std::hint::black_box(&codes);
            return [0; OUT];
        }
        let sum = kernels::into_head(&codes, [&self.head[2 * bucket], &self.head[2 * bucket + 1]]);
        const STEP: f32 = crate::nnue::head::Z1_DIV / (CODE * U);
        std::array::from_fn(|k| (sum[k] as f32 * STEP).round_ties_even() as i32)
    }
}

/// For timing only, with weights into the head of zero (values then stay): build with `LANES_PART=rows` to stop after the
/// rows, `codes` after the codes.
const PART: Option<&str> = option_env!("LANES_PART");

/// `dst = src + Σ adds - Σ subs`, a vector at a time with the rows as memory operands.
#[inline(always)]
fn fused<const A: usize, const S: usize>(dst: &mut Sums, src: &Sums, adds: [&Sums; A], subs: [&Sums; S]) {
    for i in 0..SUMS {
        let mut v = src.0[i];
        for a in adds {
            v = v.wrapping_add(a.0[i]);
        }
        for s in subs {
            v = v.wrapping_sub(s.0[i]);
        }
        dst.0[i] = v;
    }
}

/// One side's sums and the men they are of.
#[derive(Clone, Copy)]
struct Entry {
    sum: Sums,
    men: [[u64; 6]; 2],
}

/// What a side starts from when its king crossed the middle: `[side][its king on files e-h]`, the last sums worked out
/// there. They hold for the net, whatever the position.
#[derive(Clone)]
pub(crate) struct Cache {
    entries: Box<[[Entry; 2]; 2]>,
}

impl Cache {
    pub(crate) fn new(net: Option<&Lanes>) -> Self {
        let empty = Entry { sum: net.map_or(Sums([0; SUMS]), |n| n.bias), men: [[0; 6]; 2] };
        Cache { entries: Box::new([[empty; 2]; 2]) }
    }

    /// Side `p`'s sums of the position, brought up to date.
    #[inline(always)]
    pub(crate) fn side(&mut self, net: &Lanes, bb: &[[u64; 6]; 2], p: usize) -> &Sums {
        let mirror = (bb[p][5].trailing_zeros() & 7 >= 4) as usize;
        let e = &mut self.entries[p][mirror];
        let flip = p * 56 ^ mirror * 7;
        let (mut adds, mut subs) = ([0u16; 32], [0u16; 32]);
        let (mut na, mut ns) = (0, 0);
        for c in 0..2 {
            for k in 0..6 {
                let (now, old) = (bb[c][k], e.men[c][k]);
                if now == old {
                    continue;
                }
                let base = (c ^ p) * 384 + k * 64;
                for (mut m, list, n) in [(now & !old, &mut adds, &mut na), (old & !now, &mut subs, &mut ns)] {
                    while m != 0 {
                        // No more than 32 of either: a position has no more men.
                        list[*n & 31] = (base + (m.trailing_zeros() as usize ^ flip)) as u16;
                        *n += 1;
                        m &= m - 1;
                    }
                }
                e.men[c][k] = now;
            }
        }
        debug_assert!(na <= 32 && ns <= 32);
        if na + ns != 0 {
            kernels::update(&mut e.sum, &net.rows, &adds[..na.min(32)], &subs[..ns.min(32)]);
        }
        &e.sum
    }

    /// Both sides' sums of a position from these alone, and what they add (tests).
    #[cfg(test)]
    fn add(&mut self, net: &Lanes, bb: &[[u64; 6]; 2], stm: usize, bucket: usize) -> [i32; OUT] {
        let sums = [0, 1].map(|p| *self.side(net, bb, p));
        net.head(&sums, stm, bucket)
    }
}

mod kernels {
    use super::*;

    /// `sum += Σ rows[adds] - Σ rows[subs]`.
    #[inline(always)]
    pub(super) fn update(sum: &mut Sums, rows: &[Sums], adds: &[u16], subs: &[u16]) {
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        // SAFETY: AVX2 is the build's; AVX-512BW is checked.
        unsafe {
            if crate::nnue::head::kernels::pw512() != 0 {
                update512(sum, rows, adds, subs)
            } else {
                update256(sum, rows, adds, subs)
            }
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: NEON is baseline.
        unsafe {
            update_neon(sum, rows, adds, subs)
        }
        #[cfg(not(any(target_arch = "aarch64", all(target_arch = "x86_64", target_feature = "avx2"))))]
        update_plain(sum, rows, adds, subs)
    }

    #[allow(dead_code)] // tests: the reference
    pub(super) fn update_plain(sum: &mut Sums, rows: &[Sums], adds: &[u16], subs: &[u16]) {
        for (list, sign) in [(adds, 1i16), (subs, -1)] {
            for &r in list {
                sum.0.iter_mut().zip(&rows[r as usize].0).for_each(|(s, x)| *s = s.wrapping_add(x.wrapping_mul(sign)));
            }
        }
    }

    /// `N` vectors of `L` lanes at a time stay in registers while the rows go by.
    macro_rules! walk {
        ($sum:ident, $rows:ident, $adds:ident, $subs:ident, $n:literal, $l:literal, $load:ident, $store:ident, $add:ident, $sub:ident, $t:ty) => {
            for o in (0..SUMS).step_by($n * $l) {
                let s = $sum.0.as_mut_ptr().add(o);
                let mut v: [_; $n] = std::array::from_fn(|q| $load(s.add($l * q) as *const $t));
                for &r in $adds {
                    let r = $rows[r as usize].0.as_ptr().add(o);
                    for (q, v) in v.iter_mut().enumerate() {
                        *v = $add(*v, $load(r.add($l * q) as *const $t));
                    }
                }
                for &r in $subs {
                    let r = $rows[r as usize].0.as_ptr().add(o);
                    for (q, v) in v.iter_mut().enumerate() {
                        *v = $sub(*v, $load(r.add($l * q) as *const $t));
                    }
                }
                for (q, v) in v.into_iter().enumerate() {
                    $store(s.add($l * q) as *mut $t, v);
                }
            }
        };
    }

    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    #[target_feature(enable = "avx512f,avx512bw")]
    unsafe fn update512(sum: &mut Sums, rows: &[Sums], adds: &[u16], subs: &[u16]) {
        use std::arch::x86_64::*;
        // SAFETY: rows and sums are 64-byte aligned arrays of 256.
        unsafe { walk!(sum, rows, adds, subs, 8, 32, _mm512_load_si512, _mm512_store_si512, _mm512_add_epi16, _mm512_sub_epi16, __m512i) }
    }

    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    unsafe fn update256(sum: &mut Sums, rows: &[Sums], adds: &[u16], subs: &[u16]) {
        use std::arch::x86_64::*;
        // SAFETY: as above.
        unsafe { walk!(sum, rows, adds, subs, 8, 16, _mm256_load_si256, _mm256_store_si256, _mm256_add_epi16, _mm256_sub_epi16, __m256i) }
    }

    #[cfg(target_arch = "aarch64")]
    unsafe fn update_neon(sum: &mut Sums, rows: &[Sums], adds: &[u16], subs: &[u16]) {
        use std::arch::aarch64::*;
        #[inline(always)]
        unsafe fn load(p: *const i16) -> int16x8_t {
            // SAFETY: per the caller.
            unsafe { vld1q_s16(p) }
        }
        #[inline(always)]
        unsafe fn store(p: *mut i16, v: int16x8_t) {
            // SAFETY: per the caller.
            unsafe { vst1q_s16(p, v) }
        }
        // SAFETY: NEON is baseline; arrays of 256.
        unsafe { walk!(sum, rows, adds, subs, 16, 8, load, store, vaddq_s16, vsubq_s16, i16) }
    }

    /// The codes of a side's sums.
    #[inline(always)]
    pub(super) fn codes(s: &Sums, out: &mut Codes) {
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        // SAFETY: AVX2 is the build's; aligned arrays.
        unsafe {
            use std::arch::x86_64::*;
            let (one, minus, half, zero) = (_mm256_set1_epi16(ONE), _mm256_set1_epi16(-ONE), _mm256_set1_epi16(ONE / 2), _mm256_setzero_si256());
            let (s, out) = (s.0.as_ptr() as *const __m256i, out.0.as_mut_ptr() as *mut __m256i);
            for q in 0..C / 16 {
                let a = _mm256_max_epi16(_mm256_min_epi16(_mm256_load_si256(s.add(q)), one), minus);
                let g = _mm256_max_epi16(_mm256_min_epi16(_mm256_adds_epi16(_mm256_load_si256(s.add(C / 16 + q)), half), one), zero);
                _mm256_store_si256(out.add(q), _mm256_mulhrs_epi16(_mm256_slli_epi16::<5>(a), _mm256_slli_epi16::<5>(g)));
            }
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: NEON is baseline; arrays of 256 and 128.
        unsafe {
            use std::arch::aarch64::*;
            let (one, minus, half, zero) = (vdupq_n_s16(ONE), vdupq_n_s16(-ONE), vdupq_n_s16(ONE / 2), vdupq_n_s16(0));
            for q in 0..C / 8 {
                let a = vmaxq_s16(vminq_s16(vld1q_s16(s.0.as_ptr().add(8 * q)), one), minus);
                let g = vmaxq_s16(vminq_s16(vqaddq_s16(vld1q_s16(s.0.as_ptr().add(C + 8 * q)), half), one), zero);
                vst1q_s16(out.0.as_mut_ptr().add(8 * q), vqrdmulhq_s16(vshlq_n_s16::<5>(a), vshlq_n_s16::<5>(g)));
            }
        }
        #[cfg(not(any(target_arch = "aarch64", all(target_arch = "x86_64", target_feature = "avx2"))))]
        codes_plain(s, out)
    }

    #[allow(dead_code)] // tests: the reference
    pub(super) fn codes_plain(s: &Sums, out: &mut Codes) {
        for i in 0..C {
            let a = s.0[i].clamp(-ONE, ONE) as i32;
            let g = s.0[C + i].saturating_add(ONE / 2).clamp(0, ONE) as i32;
            out.0[i] = ((a * g + 16) >> 5) as i16;
        }
    }

    /// `Σ U[side][i] * codes[side][i]`.
    #[inline(always)]
    pub(super) fn into_head(codes: &[Codes; 2], u: [&Into; 2]) -> [i32; OUT] {
        let mut out = [0i32; OUT];
        #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
        // SAFETY: AVX2 is the build's, AVX-512BW is checked; all loads are within the arrays.
        unsafe {
            if crate::nnue::head::kernels::pw512() != 0 {
                into512(codes, u, &mut out)
            } else {
                into256(codes, u, &mut out)
            }
        }
        #[cfg(target_arch = "aarch64")]
        // SAFETY: NEON is baseline; all loads are within the arrays.
        unsafe {
            use std::arch::aarch64::*;
            // Four sets of sums, for the codes 0 and 4, 1 and 5, ...: with one set, each addition waits for the one
            // before (3 cycles on Apple cores), three times as long in all.
            let mut a = [[vdupq_n_s32(0); OUT / 4]; 4];
            for (codes, u) in codes.iter().zip(u) {
                for q in 0..C / 8 {
                    let c = vld1q_s16(codes.0.as_ptr().add(8 * q));
                    macro_rules! code {
                        ($l:literal) => {
                            let w = u.0.as_ptr().add((8 * q + $l) * OUT);
                            let (lo, hi) = (vld1q_s16(w), vld1q_s16(w.add(8)));
                            let a = &mut a[$l % 4];
                            a[0] = vmlal_laneq_s16::<$l>(a[0], vget_low_s16(lo), c);
                            a[1] = vmlal_high_laneq_s16::<$l>(a[1], lo, c);
                            a[2] = vmlal_laneq_s16::<$l>(a[2], vget_low_s16(hi), c);
                            a[3] = vmlal_high_laneq_s16::<$l>(a[3], hi, c);
                        };
                    }
                    code!(0);
                    code!(1);
                    code!(2);
                    code!(3);
                    code!(4);
                    code!(5);
                    code!(6);
                    code!(7);
                }
            }
            for k in 0..OUT / 4 {
                vst1q_s32(out.as_mut_ptr().add(4 * k), vaddq_s32(vaddq_s32(a[0][k], a[1][k]), vaddq_s32(a[2][k], a[3][k])));
            }
        }
        #[cfg(not(any(target_arch = "aarch64", all(target_arch = "x86_64", target_feature = "avx2"))))]
        into_plain(codes, u, &mut out);
        out
    }

    #[allow(dead_code)] // tests: the reference
    pub(super) fn into_plain(codes: &[Codes; 2], u: [&Into; 2], out: &mut [i32; OUT]) {
        for (codes, u) in codes.iter().zip(u) {
            for c in 0..C {
                for k in 0..OUT {
                    out[k] += codes.0[c] as i32 * u.0[at(c, k)] as i32;
                }
            }
        }
    }

    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    unsafe fn into256(codes: &[Codes; 2], u: [&Into; 2], out: &mut [i32; OUT]) {
        use std::arch::x86_64::*;
        // SAFETY: per the caller.
        unsafe {
            let mut a = [_mm256_setzero_si256(); 2];
            for (codes, u) in codes.iter().zip(u) {
                for j in 0..C / 2 {
                    let c = _mm256_set1_epi32((codes.0.as_ptr().add(2 * j) as *const i32).read_unaligned());
                    let w = u.0.as_ptr().add(2 * OUT * j) as *const __m256i;
                    a[0] = _mm256_add_epi32(a[0], _mm256_madd_epi16(c, _mm256_load_si256(w)));
                    a[1] = _mm256_add_epi32(a[1], _mm256_madd_epi16(c, _mm256_load_si256(w.add(1))));
                }
            }
            _mm256_storeu_si256(out.as_mut_ptr() as *mut __m256i, a[0]);
            _mm256_storeu_si256((out.as_mut_ptr() as *mut __m256i).add(1), a[1]);
        }
    }

    #[cfg(all(target_arch = "x86_64", target_feature = "avx2"))]
    #[target_feature(enable = "avx512f,avx512bw")]
    unsafe fn into512(codes: &[Codes; 2], u: [&Into; 2], out: &mut [i32; OUT]) {
        use std::arch::x86_64::*;
        // SAFETY: per the caller.
        unsafe {
            let mut a = [_mm512_setzero_si512(); 2];
            for (codes, u) in codes.iter().zip(u) {
                for j in 0..C / 2 {
                    let c = _mm512_set1_epi32((codes.0.as_ptr().add(2 * j) as *const i32).read_unaligned());
                    let w = _mm512_load_si512(u.0.as_ptr().add(2 * OUT * j) as *const __m512i);
                    a[j % 2] = _mm512_add_epi32(a[j % 2], _mm512_madd_epi16(c, w));
                }
            }
            _mm512_storeu_si512(out.as_mut_ptr() as *mut __m512i, _mm512_add_epi32(a[0], a[1]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nnue::{Network, NnueState};
    use crate::tt::splitmix64;
    use crate::{Board, Color, PieceType};
    use std::sync::Arc;

    /// A block with values drawn from `seed`: rows and bias up to `row`, `U` up to `u` (in steps).
    pub(crate) fn block(seed: u64, row: i64, u: i64) -> Vec<u8> {
        let mut s = seed;
        let mut draw = |most: i64| (splitmix64(&mut s) % (2 * most as u64 + 1)) as i64 - most;
        let mut data = Vec::with_capacity(BYTES - HEADER);
        for _ in 0..SUMS + MEN * SUMS {
            data.extend((draw(row) as i16).to_le_bytes());
        }
        for _ in 0..BUCKETS * 2 * C * OUT {
            data.extend((draw(u) as i16).to_le_bytes());
        }
        seal(&data)
    }
    fn seal(data: &[u8]) -> Vec<u8> {
        let mut b = Vec::from(MAGIC);
        b.extend([1, 0]);
        b.extend((C as u16).to_le_bytes());
        b.extend([0; 4]);
        b.extend(crate::rel::adler32([data, &[]]).to_le_bytes());
        b.extend(data);
        b
    }

    /// Word `i` of a block's data.
    fn word(b: &[u8], i: usize) -> i64 {
        i16::from_le_bytes([b[HEADER + 2 * i], b[HEADER + 2 * i + 1]]) as i64
    }

    /// What the lanes add, by a definition of its own: a board of characters, seen from each side, and plain loops.
    fn defined(b: &[u8], board: &Board) -> [i32; OUT] {
        let stm = (board.side_to_move == Color::Black) as usize;
        let pieces = board.bb.occ_all().count_ones() as usize;
        let bucket = (pieces.saturating_sub(2) * BUCKETS / 32).min(BUCKETS - 1);
        let mut out = [0i64; OUT];
        for side in 0..2 {
            let me = stm ^ side;
            let king = (0..64).find(|&s| board.squares[s].is_some_and(|p| p.color as usize == me && p.kind == PieceType::King)).unwrap();
            let mut seen = [None; 64];
            for s in 0..64 {
                if let Some(p) = board.squares[s] {
                    let (mut f, mut r) = (s % 8, s / 8);
                    if me == 1 {
                        r = 7 - r;
                    }
                    if king % 8 >= 4 {
                        f = 7 - f;
                    }
                    seen[r * 8 + f] = Some((p.color as usize != me) as usize * 6 + p.kind as usize);
                }
            }
            let mut sum: Vec<i64> = (0..SUMS).map(|i| word(b, i)).collect();
            for (s, x) in seen.iter().enumerate().filter_map(|(s, x)| x.map(|x| (s, x))) {
                for (i, v) in sum.iter_mut().enumerate() {
                    *v += word(b, SUMS + (x * 64 + s) * SUMS + i);
                }
            }
            for c in 0..C {
                let a = sum[c].clamp(-512, 512);
                let g = (sum[C + c] + 256).clamp(0, 512);
                let code = (a * g + 16).div_euclid(32);
                for (k, out) in out.iter_mut().enumerate() {
                    *out += code * word(b, SUMS + MEN * SUMS + ((bucket * 2 + side) * C + c) * OUT + k);
                }
            }
        }
        std::array::from_fn(|k| (out[k] as f32 * (crate::nnue::head::Z1_DIV / (CODE * U))).round_ties_even() as i32)
    }

    fn net(block: &[u8]) -> Arc<Network> {
        let mut file = Network::embedded_joined();
        file.extend(block);
        Arc::new(Network::from_bytes(&file).unwrap())
    }

    /// The kernels against the plain loops, sums far beyond the clip included.
    #[test]
    fn kernels_match_the_plain_loops() {
        let mut seed = 3;
        let mut draw = move |most: i64| ((splitmix64(&mut seed) % (2 * most as u64 + 1)) as i64 - most) as i16;
        for t in 0..300 {
            let rows: Vec<Sums> = (0..40).map(|_| Sums(std::array::from_fn(|_| draw(900)))).collect();
            let mut a = Sums(std::array::from_fn(|_| draw(if t % 3 == 0 { 30000 } else { 700 })));
            let mut b = a;
            let adds: Vec<u16> = (0..t % 33).map(|_| draw(19) as u16 % 40).collect();
            let subs: Vec<u16> = (0..t % 7).map(|i| i as u16 + 3).collect();
            kernels::update(&mut a, &rows, &adds, &subs);
            kernels::update_plain(&mut b, &rows, &adds, &subs);
            assert_eq!(a.0, b.0);
            let mut codes = [Codes([0; C]); 2];
            for c in codes.iter_mut() {
                let mut plain = Codes([0; C]);
                let mut s = a;
                s.0.iter_mut().for_each(|x| *x = x.wrapping_add(draw(600)));
                kernels::codes(&s, c);
                kernels::codes_plain(&s, &mut plain);
                assert_eq!(c.0, plain.0);
            }
            let u = [Into(std::array::from_fn(|_| draw(100))), Into(std::array::from_fn(|_| draw(100)))];
            let mut plain = [0; OUT];
            kernels::into_plain(&codes, [&u[0], &u[1]], &mut plain);
            assert_eq!(kernels::into_head(&codes, [&u[0], &u[1]]), plain);
        }
    }

    #[test]
    fn a_damaged_block_is_refused() {
        let good = block(1, 300, 20);
        assert!(Lanes::from_bytes(&good).is_ok());
        let mut bad = good.clone();
        bad[100] ^= 1;
        assert!(Lanes::from_bytes(&bad).err().unwrap().contains("checksum"));
        assert!(Lanes::from_bytes(&block(1, 32000, 20)).err().unwrap().contains("16 bits"));
        assert!(Lanes::from_bytes(&block(1, 300, 32000)).err().unwrap().contains("32 bits"));
        assert_eq!(split(&good).0.len(), 0);
        assert!(split(&good[1..]).1.is_none());
    }

    /// Random games through real moves, with moves taken back and positions that are not evaluated: the sums the cache
    /// gives are those by the definition, and evaluations those of a fresh state.
    #[test]
    fn updates_match_the_definition() {
        let b = block(7, 200, 30);
        let tables = Lanes::from_bytes(&b).unwrap();
        let with = net(&b);
        let without = Arc::new(Network::from_bytes(&Network::embedded_joined()).unwrap());
        let mut seed = 11;
        let mut random = |n: usize| (splitmix64(&mut seed) >> 1) as usize % n;
        // Captures, en passant, promotions, castling, kings that crossed the middle, moves taken back, changed values.
        let mut seen = [0usize; 7];
        let mut moves = Vec::new();
        let mut cache = Cache::new(Some(&tables));
        for game in 0..60 {
            let mut board = Board::new();
            board.set_fen(
                [
                    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                    "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 w - - 0 1",
                    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                    "rnbqkb1r/ppp1pppp/8/3pP3/8/8/PPPP1PPP/RNBQKBNR w KQkq d6 0 3",
                    "3k4/pp5p/8/8/8/8/PP5P/4K3 b - - 0 1",
                ][game % 5],
            );
            board.attach_nnue(Some(with.clone()));
            let mut undo = Vec::new();
            for _ply in 0..150 {
                board.generate_legal_moves(false, &mut moves);
                if !undo.is_empty() && (moves.is_empty() || random(6) == 0) {
                    let (mv, u) = undo.pop().unwrap();
                    board.undo_move(mv, u);
                    seen[5] += 1;
                } else if moves.is_empty() {
                    break;
                } else {
                    let mut mv = moves[random(moves.len())];
                    if random(2) == 0 {
                        mv = moves.iter().copied().find(|m| m.is_en_passant() || m.is_castle() || m.promotion().is_some()).unwrap_or(mv);
                    }
                    let king = board.squares[mv.from() as usize].unwrap().kind == PieceType::King;
                    let capture = board.squares[mv.to() as usize].is_some();
                    let crossed = king && (mv.from() % 8 >= 4) != (mv.to() % 8 >= 4);
                    for (n, is) in [capture, mv.is_en_passant(), mv.promotion().is_some(), mv.is_castle(), crossed].into_iter().enumerate() {
                        seen[n] += is as usize;
                    }
                    let u = board.make_move(mv);
                    undo.push((mv, u));
                }
                if random(3) == 0 {
                    continue;
                }
                let stm = (board.side_to_move == Color::Black) as usize;
                let bucket = crate::nnue::bucket(board.bb.occ_all().count_ones());
                let want = defined(&b, &board);
                assert_eq!(cache.add(&tables, &board.bb.pieces, stm, bucket), want, "game {game}");
                assert_eq!(Cache::new(Some(&tables)).add(&tables, &board.bb.pieces, stm, bucket), want);
                // The sums carried from ply to ply, then the whole evaluation against a fresh state.
                assert_eq!(board.nnue.as_ref().unwrap().lanes_add(&board), want, "game {game}");
                let e = board.nnue.as_ref().unwrap().evaluate_board(&board);
                assert_eq!(e, NnueState::<crate::nnue::Active>::new(with.clone(), &board).evaluate_board(&board), "game {game}");
                seen[6] += (e != NnueState::<crate::nnue::Active>::new(without.clone(), &board).evaluate_board(&board)) as usize;
            }
        }
        assert!(seen.iter().all(|&n| n > 5), "{seen:?}");
    }

    /// A trained `.tree` file (32-bit floats, as `scripts/lanes_pack.py` reads it) in floats against the engine's whole
    /// numbers, over random games: `LANES_TREE=<file> LANES_NET=<the packed net>`.
    #[test]
    #[ignore]
    fn against_floats() {
        let tree: Vec<f32> = std::fs::read(std::env::var("LANES_TREE").unwrap()).unwrap().chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
        let tables = Lanes::from_bytes(split(&std::fs::read(std::env::var("LANES_NET").unwrap()).unwrap()).1.unwrap()).unwrap();
        let (bias, u) = (MEN * SUMS, MEN * SUMS + SUMS);
        let (mut seed, mut moves, mut cache) = (9u64, Vec::new(), Cache::new(Some(&tables)));
        let (mut n, mut sum, mut worst, mut size) = (0usize, 0.0f64, 0.0f64, 0.0f64);
        for fen in crate::uci::BENCH_FENS.iter().cycle().take(500) {
            let mut board = Board::new();
            board.set_fen(fen);
            for _ in 0..40 {
                board.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                board.make_move(moves[(splitmix64(&mut seed) >> 1) as usize % moves.len()]);
                let stm = (board.side_to_move == Color::Black) as usize;
                let bucket = crate::nnue::bucket(board.bb.occ_all().count_ones());
                let got = cache.add(&tables, &board.bb.pieces, stm, bucket);
                let mut z = [0.0f32; OUT];
                for side in 0..2 {
                    let me = stm ^ side;
                    let king = board.bb.pieces[me][5].trailing_zeros() as usize;
                    let flip = me * 56 ^ if king % 8 >= 4 { 7 } else { 0 };
                    let mut s: Vec<f32> = tree[bias..bias + SUMS].to_vec();
                    for (sq, p) in board.squares.iter().enumerate().filter_map(|(sq, p)| p.map(|p| (sq, p))) {
                        let row = (p.color as usize ^ me) * 384 + p.kind as usize * 64 + (sq ^ flip);
                        s.iter_mut().zip(&tree[row * SUMS..]).for_each(|(s, x)| *s += x);
                    }
                    for c in 0..C {
                        let code = s[c].clamp(-1.0, 1.0) * (0.5 + s[C + c]).clamp(0.0, 1.0);
                        let w = &tree[u + ((bucket * 2 + side) * C + c) * OUT..];
                        z.iter_mut().zip(w).for_each(|(z, w)| *z += code * w);
                    }
                }
                for k in 0..OUT {
                    let d = (got[k] as f64 / crate::nnue::head::Z1_DIV as f64 - z[k] as f64).abs();
                    (n, sum, worst, size) = (n + 1, sum + d * d, worst.max(d), size + (z[k] as f64).powi(2));
                }
            }
        }
        println!("{n} sums: rms {:.5}, off by rms {:.6}, at most {:.5}", (size / n as f64).sqrt(), (sum / n as f64).sqrt(), worst);
    }

    /// With `U` of zeros every value is that of the net without lanes: the condition for timing on one tree.
    #[test]
    fn zero_u_changes_nothing() {
        let with = net(&block(5, 300, 0));
        let without = Arc::new(Network::from_bytes(&Network::embedded_joined()).unwrap());
        for fen in crate::uci::BENCH_FENS {
            let mut board = Board::new();
            board.set_fen(fen);
            assert_eq!(NnueState::<crate::nnue::Active>::new(with.clone(), &board).evaluate_board(&board), NnueState::<crate::nnue::Active>::new(without.clone(), &board).evaluate_board(&board), "{fen}");
        }
    }
}
