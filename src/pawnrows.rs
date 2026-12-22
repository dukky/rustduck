//! Pawn-structure inputs into the head's first layer (experimental, off
//! unless rows are loaded with `setoption name PawnFile value <path|zero>`;
//! docs/archive/pawn-inputs-2026-12-22.md).
//!
//! Each active feature (`each`, the trainer's `pawns.rs`) adds a row of `H1`
//! values to the head's L1 pre-activations. The sum depends only on the two
//! pawn sets and the side to move, so it is cached per thread.
//!
//! Row file: `FEATURES * H1` little-endian i16 at `HEAD_Q`, or the trainer's
//! `<net>.thr`, whose first 768 rows are the (unused) threat rows.
//! `zero` = zero rows (speed measurements: identical tree, full cost).

use crate::nnue::head::H1;
use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering};

/// passed: no enemy pawn ahead on its own or a neighbouring file; isolated: no
/// friend on a neighbouring file; doubled: a friend elsewhere on its file;
/// backward: friends on neighbouring files, all of them ahead, and the square
/// in front attacked by an enemy pawn; phalanx: a friend beside it; protected:
/// a friend defends it; passed pair: passed, with a passed friend on a
/// neighbouring file; rammed: an enemy pawn directly in front.
pub(crate) const KINDS: usize = 8;
pub(crate) const FEATURES: usize = KINDS * 128 + 24;
const A: u64 = 0x0101_0101_0101_0101;

const fn beside(b: u64) -> u64 {
    (b & !A) >> 1 | (b & !(A << 7)) << 1
}
const fn fill(b: u64) -> u64 {
    let b = b | b << 8 | b >> 8;
    let b = b | b << 16 | b >> 16;
    b | b << 32 | b >> 32
}
/// Every square ahead (north) of `b`, exclusive.
const fn north(b: u64) -> u64 {
    let b = b << 8;
    let b = b | b << 8;
    let b = b | b << 16;
    b | b << 32
}

/// The kinds' sets for pawns `p` moving north against `e`.
fn sets(p: u64, e: u64) -> [u64; KINDS] {
    let (s, es) = (p.swap_bytes(), e.swap_bytes());
    let espan = north(es).swap_bytes(); // squares ahead of enemy pawns
    let passed = p & !(espan | beside(espan));
    let near = beside(fill(p));
    let isolated = p & !near;
    let doubled = p & (north(p) | north(s).swap_bytes());
    // Neighbours level with or behind the pawn.
    let support = beside(p | north(p));
    let backward = p & near & !support & (beside(e) >> 8) >> 8;
    let protected = p & beside(p << 8);
    [passed, isolated, doubled, backward, p & beside(p), protected, passed & beside(fill(passed)), p & e >> 8]
}

/// Calls `f` with every active feature of pawns `w`, `b` (0-based).
#[inline(always)]
pub(crate) fn each(w: u64, b: u64, stm_black: bool, mut f: impl FnMut(usize)) {
    let (own, opp) = if stm_black { (b.swap_bytes(), w.swap_bytes()) } else { (w, b) };
    let (so, se) = (sets(own, opp), sets(opp.swap_bytes(), own.swap_bytes()));
    for k in 0..KINDS {
        for (rel, mut x) in [(0, so[k]), (1, se[k].swap_bytes())] {
            while x != 0 {
                f(k * 128 + rel * 64 + x.trailing_zeros() as usize);
                x &= x - 1;
            }
        }
    }
    let (fo, fe) = (!fill(own) as u8, !fill(opp) as u8);
    for (k, m) in [fo, fe, fo & fe].into_iter().enumerate() {
        for i in 0..8 {
            if m >> i & 1 == 1 {
                f(KINDS * 128 + k * 8 + i);
            }
        }
    }
}

pub(crate) type Rows = Vec<[i32; H1]>;

static ROWS: AtomicPtr<Rows> = AtomicPtr::new(std::ptr::null_mut());
/// Raised by `install`, so caches filled with other rows are dropped.
static GENERATION: AtomicU32 = AtomicU32::new(0);

/// The loaded rows, if any.
#[inline(always)]
pub(crate) fn rows() -> Option<&'static Rows> {
    let p = ROWS.load(Ordering::Acquire);
    // SAFETY: set only by `install`, from a leaked Box that is never freed.
    if p.is_null() { None } else { Some(unsafe { &*p }) }
}

/// Replace the rows (None = off). Old rows are leaked on purpose: a search
/// thread may still hold a reference, and loads are rare.
pub(crate) fn install(rows: Option<Rows>) {
    let p = rows.map(|r| Box::into_raw(Box::new(r))).unwrap_or(std::ptr::null_mut());
    ROWS.store(p, Ordering::Release);
    GENERATION.fetch_add(1, Ordering::Release);
}

/// `zero` or a path to a row file.
pub(crate) fn load(spec: &str) -> Result<Rows, String> {
    let mut out = vec![[0i32; H1]; FEATURES];
    if spec.eq_ignore_ascii_case("zero") {
        return Ok(out);
    }
    let bytes = std::fs::read(spec).map_err(|e| format!("cannot read {spec}: {e}"))?;
    let (row, own) = (2 * H1, FEATURES * H1 * 2);
    if bytes.len() != own && bytes.len() != own + 768 * row {
        return Err(format!("row file is {} bytes, expected {own} or {}", bytes.len(), own + 768 * row));
    }
    for (i, c) in bytes[bytes.len() - own..].chunks_exact(2).enumerate() {
        let w = i16::from_le_bytes([c[0], c[1]]) as f64 / crate::nnue::head::HEAD_Q as f64;
        out[i / H1][i % H1] = (w * crate::nnue::head::Z1_DIV as f64).round() as i32;
    }
    Ok(out)
}

/// The z1 offset of a pawn structure: the sum of its features' rows.
pub(crate) fn sum(rows: &Rows, w: u64, b: u64, stm_black: bool) -> [i32; H1] {
    let mut o = [0i32; H1];
    each(w, b, stm_black, |f| {
        for (x, y) in o.iter_mut().zip(&rows[f]) {
            *x = x.wrapping_add(*y);
        }
    });
    o
}

const CACHE_BITS: u32 = 12;

#[repr(C, align(64))]
#[derive(Clone)]
struct Entry {
    off: [i32; H1],
    /// White pawns (bit 0 = Black to move) and black pawns: a hit is exact.
    /// `!0` never occurs.
    key: [u64; 2],
}

struct Cache {
    generation: u32,
    e: Vec<Entry>,
}

thread_local! {
    static CACHE: std::cell::RefCell<Cache> = const { std::cell::RefCell::new(Cache { generation: 0, e: Vec::new() }) };
}

/// `sum`, through this thread's cache.
#[inline(always)]
pub(crate) fn offset(rows: &Rows, w: u64, b: u64, stm_black: bool, off: &mut [i32; H1]) {
    CACHE.with_borrow_mut(|c| {
        let g = GENERATION.load(Ordering::Acquire);
        if c.generation != g {
            c.generation = g;
            c.e = vec![Entry { off: [0; H1], key: [!0; 2] }; 1 << CACHE_BITS];
        }
        let key = [w | stm_black as u64, b];
        let h = (key[0] ^ b.rotate_left(29)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let e = &mut c.e[(h >> (64 - CACHE_BITS)) as usize];
        if e.key != key {
            fill_entry(e, rows, w, b, stm_black);
        }
        *off = e.off;
        count(w, b, stm_black);
    })
}

#[cold]
#[inline(never)]
fn fill_entry(e: &mut Entry, rows: &Rows, w: u64, b: u64, stm_black: bool) {
    e.off = sum(rows, w, b, stm_black);
    e.key = [w | stm_black as u64, b];
}

#[inline(always)]
fn count(_w: u64, _b: u64, _s: bool) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_position() {
        // White: a5 passed; d4 rammed by d5, protected by c3; c3 backward (d5 hits c4). Black: d5.
        let mut v = vec![];
        each(1 << 32 | 1 << 27 | 1 << 18, 1 << 35, false, |f| v.push(f));
        let k = |k: usize, rel: usize, sq: usize| k * 128 + rel * 64 + sq;
        let t = KINDS * 128;
        let mut want = vec![k(0, 0, 32), k(1, 0, 32), k(1, 1, 35), k(3, 0, 18), k(5, 0, 27), k(7, 0, 27), k(7, 1, 35)];
        want.extend([1, 4, 5, 6, 7].map(|f| t + f));
        want.extend([0, 1, 2, 4, 5, 6, 7].map(|f| t + 8 + f));
        want.extend([1, 4, 5, 6, 7].map(|f| t + 16 + f));
        assert_eq!(v, want);
    }

    #[test]
    fn cache_returns_the_plain_sum_and_drops_old_rows() {
        let rows = |k: i32| -> Rows { (0..FEATURES as i32).map(|f| std::array::from_fn(|j| k * f + j as i32)).collect() };
        let mut x = 7u64;
        for k in [1, 3] {
            let r = rows(k);
            GENERATION.fetch_add(1, Ordering::Release);
            for i in 0..20_000 {
                x = x.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
                let y = x.rotate_left(23);
                let (w, b) = ((y % 97) << 8 | (y % 11) << 24, (y % 89) << 40);
                let mut off = [0; H1];
                offset(&r, w, b, i % 2 == 0, &mut off);
                assert_eq!(off, sum(&r, w, b, i % 2 == 0));
            }
        }
    }
}
