//! feed: the trainer's stream (shuffled stored positions) as arrays for net.py, through a C interface.
//! Per position and perspective (0 = side to move): the pieces' rows (own/other, kind, square; king square apart) and the
//! relations: a pair (A, V) of pieces where A's attack set on the present occupancy holds V's square and V is no king,
//! with the row number of the shipped net's relation inputs (75,040) and the two pieces it joins. Written anew from that
//! definition; `rows_agree` in check.sh compares it with the trainer of branch xray-inputs-1230.

use nnue_trainer::{stream::{open_sources, Stream}, wdl_skip_prob, Rec, REC};
use std::{collections::HashSet, ffi::{c_char, CStr}, path::PathBuf};

pub const PAIRS: usize = 3752;
pub const ROWS: usize = 2 * PAIRS * 10;

const STEPS: [(i32, i32); 8] = [(1, 1), (1, -1), (-1, 1), (-1, -1), (0, 1), (0, -1), (1, 0), (-1, 0)];
const JUMPS: [(i32, i32); 8] = [(1, 2), (2, 1), (-1, 2), (-2, 1), (1, -2), (2, -1), (-1, -2), (-2, -1)];

/// Squares attacked by a piece (kind 0 = a pawn moving north, 6 = south) with these squares taken.
pub fn attacks(kind: usize, s: usize, occ: u64) -> u64 {
    let (f, r) = ((s % 8) as i32, (s / 8) as i32);
    let mut m = 0u64;
    let mut go = |d: (i32, i32), far: bool| {
        let (mut x, mut y) = (f + d.0, r + d.1);
        while (0..8).contains(&x) && (0..8).contains(&y) {
            let b = 1u64 << (y * 8 + x);
            m |= b;
            if !far || occ & b != 0 { break }
            x += d.0;
            y += d.1;
        }
    };
    match kind {
        0 | 6 => { let y = if kind == 0 { 1 } else { -1 }; go((1, y), false); go((-1, y), false) }
        1 => JUMPS.iter().for_each(|&d| go(d, false)),
        2 => STEPS[..4].iter().for_each(|&d| go(d, true)),
        3 => STEPS[4..].iter().for_each(|&d| go(d, true)),
        4 => STEPS.iter().for_each(|&d| go(d, true)),
        _ => STEPS.iter().for_each(|&d| go(d, false)),
    }
    m
}

pub struct Tables { reach: [[u64; 64]; 7], base: [[u32; 64]; 7] }
impl Tables {
    pub fn new() -> Self {
        let mut t = Tables { reach: [[0; 64]; 7], base: [[0; 64]; 7] };
        for k in 0..7 { for s in 0..64 {
            // no pawn stands on the first or last rank
            if (k == 0 || k == 6) && (s < 8 || s > 55) { continue }
            t.reach[k][s] = attacks(k, s, 0);
        } }
        for order in [[0, 1, 2, 3, 4, 5], [6, 1, 2, 3, 4, 5]] {
            let mut n = 0;
            for k in order { for s in 0..64 { t.base[k][s] = n; n += t.reach[k][s].count_ones(); } }
            assert_eq!(n as usize, PAIRS);
        }
        t
    }
    /// colours 0 = the perspective's own, squares seen from it
    pub fn row(&self, ca: usize, ka: usize, a: usize, cv: usize, kv: usize, v: usize) -> usize {
        let k = if ca == 1 && ka == 0 { 6 } else { ka };
        let below = (self.reach[k][a] & ((1u64 << v) - 1)).count_ones();
        (ca * PAIRS + (self.base[k][a] + below) as usize) * 10 + cv * 5 + kv
    }
}

/// The arrays of one batch; capacities: pieces 32 n, relations `cap`.
#[repr(C)]
pub struct Out {
    pptr: *mut i32, eptr: *mut i32,          // n + 1
    psq: *mut i32, kb: *mut i32,             // [2][P], [2][n]
    rel: *mut i32,                           // [2][E]
    ea: *mut i32, ev: *mut i32,              // E: slots of attacker and victim
    ma: *mut i32, mv: *mut i32,              // the same, dealt out at random within the position (the control)
    bucket: *mut i32, target: *mut f32,      // n
    cap: i64,
}

fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ x >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ x >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ x >> 31
}
/// Board and side to move.
pub fn key(r: &[u8]) -> u64 {
    let w = |i: usize| u64::from_le_bytes(r[i..i + 8].try_into().unwrap());
    mix(mix(mix(w(0)) ^ w(8)) ^ w(16)) ^ mix(r[27] as u64 + 77)
}

/// Pieces and relations of `recs`. Returns the numbers of pieces and relations, or None if `cap` is too small.
/// # Safety
/// `o` points to arrays of the sizes given there.
pub unsafe fn fill(t: &Tables, recs: &[Rec], o: &Out) -> Option<(usize, usize)> {
    let n = recs.len();
    let (mut np, mut ne) = (0usize, 0usize);
    let pmax = recs.iter().map(|r| u64::from_le_bytes(r[..8].try_into().unwrap()).count_ones() as usize).sum::<usize>();
    let cap = o.cap as usize;
    for (i, r) in recs.iter().enumerate() {
        *o.pptr.add(i) = np as i32;
        *o.eptr.add(i) = ne as i32;
        let occ = u64::from_le_bytes(r[..8].try_into().unwrap());
        let (mut sq, mut pc, mut c, mut x) = ([0usize; 32], [0usize; 32], 0, occ);
        let mut slot = [0usize; 64];
        let mut ksq = [0usize; 2];
        while x != 0 {
            let s = x.trailing_zeros() as usize;
            x &= x - 1;
            let nib = (r[8 + c / 2] >> (4 * (c & 1)) & 15) as usize;
            if nib & 7 == 5 { ksq[nib >> 3] = s }
            (sq[c], pc[c], slot[s]) = (s, nib, c);
            c += 1;
        }
        let stm = (r[27] == 1) as usize;
        let persp = [stm, 1 - stm];
        let flip = persp.map(|p| { let v = if p == 1 { 56 } else { 0 }; v ^ if ksq[p] % 8 > 3 { 7 } else { 0 } });
        for p in 0..2 {
            let k = ksq[persp[p]] ^ flip[p];
            *o.kb.add(p * n + i) = (k / 8 * 4 + k % 8) as i32;
            for j in 0..c {
                *o.psq.add(p * pmax + np + j) = (((pc[j] >> 3 != persp[p]) as usize * 6 + (pc[j] & 7)) * 64 + (sq[j] ^ flip[p])) as i32;
            }
        }
        let e0 = ne;
        for a in 0..c {
            let (ca, ka) = (pc[a] >> 3, pc[a] & 7);
            let mut m = occ & attacks(if ka == 0 && ca == 1 { 6 } else { ka }, sq[a], occ);
            while m != 0 {
                let v = slot[m.trailing_zeros() as usize];
                m &= m - 1;
                let (cv, kv) = (pc[v] >> 3, pc[v] & 7);
                if kv == 5 { continue }
                if ne == cap { return None }
                *o.ea.add(ne) = (np + a) as i32;
                *o.ev.add(ne) = (np + v) as i32;
                for p in 0..2 {
                    *o.rel.add(p * cap + ne) = t.row((ca != persp[p]) as usize, ka, sq[a] ^ flip[p], (cv != persp[p]) as usize, kv, sq[v] ^ flip[p]) as i32;
                }
                ne += 1;
            }
        }
        // The control: the same 2 e places (each relation reaches its attacker and its victim), dealt anew among all relations of the board, by a
        // shuffle that depends on the position alone. Every piece keeps the number of messages it gets.
        let e = ne - e0;
        let place = |q: usize| if q < e { o.ma.add(e0 + q) } else { o.mv.add(e0 + q - e) };
        for q in 0..e { *o.ma.add(e0 + q) = *o.ea.add(e0 + q); *o.mv.add(e0 + q) = *o.ev.add(e0 + q); }
        let mut h = key(r);
        for q in (1..2 * e).rev() { h = mix(h); std::ptr::swap(place(q), place((h % (q as u64 + 1)) as usize)); }
        *o.bucket.add(i) = (c.saturating_sub(2) * 8 / 32).min(7) as i32;
        let (mut wdl, mut sc) = (r[26] as f32 / 2.0, i16::from_le_bytes([r[24], r[25]]) as f32);
        if stm == 1 { wdl = 1.0 - wdl; sc = -sc }
        *o.target.add(i) = 0.5 * wdl + 0.5 / (1.0 + (-sc / 400.0).exp());
        np += c;
    }
    *o.pptr.add(n) = np as i32;
    *o.eptr.add(n) = ne as i32;
    Some((np, ne))
}

pub struct Feed { s: Option<Stream>, t: Tables, not: HashSet<u64>, rng: u64, buf: Vec<Rec>, rest: Vec<Rec>, skip: f32, left_out: u64, read: u64 }

unsafe fn recs<'a>(p: *const u8, n: i64) -> &'a [Rec] { if n == 0 { &[] } else { std::slice::from_raw_parts(p as *const Rec, n as usize) } }

/// `paths`: one file a line ("" = no stream, for `feats` only). `not`: records never to be given out (same board and side to move).
/// # Safety
/// C strings and arrays as said.
#[no_mangle]
pub unsafe extern "C" fn feed_open(paths: *const c_char, cap: i64, seed: u64, stride: u64, skip: f32, not: *const u8, n_not: i64) -> *mut Feed {
    let p: Vec<PathBuf> = CStr::from_ptr(paths).to_str().unwrap().lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    let s = (!p.is_empty()).then(|| Stream::with_stride(open_sources(&p), cap as usize, 0, seed, stride));
    let not = recs(not, n_not).iter().map(|r| key(r)).collect();
    Box::into_raw(Box::new(Feed { s, t: Tables::new(), not, rng: mix(seed ^ 0x51AB), buf: vec![], rest: vec![], skip, left_out: 0, read: 0 }))
}
/// The next `n` positions into `o`; returns the relations in the high and the pieces in the low 32 bits, -1 = `cap` too small.
/// # Safety
/// As `fill`.
#[no_mangle]
pub unsafe extern "C" fn feed_next(f: *mut Feed, n: i64, o: *const Out, raw: *mut u8) -> i64 {
    let f = &mut *f;
    let n = n as usize;
    while f.rest.len() < n {
        f.s.as_mut().unwrap().batch(&mut f.buf, 4096);
        f.read += 4096;
        for r in &f.buf {
            f.rng = mix(f.rng);
            if (f.rng >> 40) as f32 / (1u64 << 24) as f32 >= wdl_skip_prob(r, f.skip) {
                if f.not.contains(&key(r)) { f.left_out += 1 } else { f.rest.push(*r) }
            }
        }
    }
    let k = fill(&f.t, &f.rest[..n], &*o).map_or(-1, |(p, e)| (e << 32 | p) as i64);
    if !raw.is_null() { std::ptr::copy_nonoverlapping(f.rest.as_ptr() as *const u8, raw, n * REC) }
    f.rest.drain(..n);
    k
}
/// # Safety
/// As `fill`.
#[no_mangle]
pub unsafe extern "C" fn feed_feats(f: *const Feed, r: *const u8, n: i64, o: *const Out) -> i64 {
    fill(&(*f).t, recs(r, n), &*o).map_or(-1, |(p, e)| (e << 32 | p) as i64)
}
/// Records read and those left out as judged or validation positions.
/// # Safety
/// `out` holds two numbers.
#[no_mangle]
pub unsafe extern "C" fn feed_counts(f: *const Feed, out: *mut u64) { *out = (*f).read; *out.add(1) = (*f).left_out }
/// Records `at..at + n` of a stored file in their order (neighbours of a game).
/// # Safety
/// `out` holds `n` records.
#[no_mangle]
pub unsafe extern "C" fn feed_raw(path: *const c_char, chunk: i64, n: i64, out: *mut u8) -> i64 {
    let s = &open_sources(&[PathBuf::from(CStr::from_ptr(path).to_str().unwrap())])[0];
    let mut v = vec![];
    let mut c = chunk as usize;
    while v.len() < n as usize && c < s.chunks() { s.read_chunk(c, &mut v).unwrap(); c += 1 }
    let m = v.len().min(n as usize);
    std::ptr::copy_nonoverlapping(v.as_ptr() as *const u8, out, m * REC);
    m as i64
}
/// # Safety
/// `f` from `feed_open`, not used again.
#[no_mangle]
pub unsafe extern "C" fn feed_free(f: *mut Feed) { drop(Box::from_raw(f)) }
/// For each of the 75,040 rows its number among the 7,680 that leave out the attacker's square: attacker's colour and kind (12), victim's (10), victim's square.
/// # Safety
/// `out` holds `ROWS` numbers.
#[no_mangle]
pub unsafe extern "C" fn feed_kinds(out: *mut i32) {
    let t = Tables::new();
    for ca in 0..2 { for ka in 0..6 { for a in 0..64 { for v in 0..64 {
        if t.reach[if ca == 1 && ka == 0 { 6 } else { ka }][a] >> v & 1 == 1 { for w in 0..10 {
            *out.add(t.row(ca, ka, a, w / 5, w % 5, v)) = (((ca * 6 + ka) * 10 + w) * 64 + v) as i32;
        } }
    } } } }
}
