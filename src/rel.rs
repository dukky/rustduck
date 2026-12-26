//! Relation inputs (experimental; the trainer's `--rel`, tools/nnue-trainer/src/rel.rs): one feature per
//! pair of pieces (A, V) where A's plain attack set holds V's square and V is no king. A side accumulator
//! per ply holds the sums of the rows; a move changes it by the relations of the pieces that moved, that
//! attack or stop attacking a changed square, and of the sliders whose lines it opens or closes.
use crate::bitboard::{bishop_attacks, king_attacks, knight_attacks, pawn_attackers, rook_attacks, BoardBB};

/// Most relations of a position (the trainer keeps as many).
pub(crate) const MAX: usize = 256;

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
/// Per kind (6 = a pawn moving south) and square: the squares reached on an empty board and the pairs before it.
static PAIR: ([[(u64, u32); 64]; 7], u32) = {
    let mut t = [[(0u64, 0u32); 64]; 7];
    let mut n = 0;
    let mut k = 0;
    while k < 7 {
        if k == 6 {
            n = 0;
        }
        let mut s = 0;
        while s < 64 {
            let m = reach(k, s);
            t[k][s] = (m, n);
            n += m.count_ones();
            s += 1;
        }
        k += 1;
    }
    (t, 3752)
};
pub(crate) const PAIRS: usize = 3752;
pub(crate) const FULL: usize = 2 * PAIRS * 10;
pub(crate) const KINDS: usize = 12 * 10 * 64;

/// The trainer's `rel::index`: colours 0 = the perspective's own.
#[inline(always)]
pub(crate) fn index(full: bool, ca: usize, ka: usize, a: usize, cv: usize, kv: usize, v: usize) -> usize {
    if !full {
        return ((ca * 6 + ka) * 10 + cv * 5 + kv) * 64 + v;
    }
    let (m, base) = PAIR.0[if ca == 1 && ka == 0 { 6 } else { ka }][a];
    (ca * PAIRS + base as usize + (m & ((1u64 << v) - 1)).count_ones() as usize) * 10 + cv * 5 + kv
}

/// A relation without a perspective: attacker (colour, kind, square), victim (same).
pub(crate) type Pair = [u8; 6];

#[inline(always)]
fn attacks(c: usize, k: usize, s: usize, occ: u64) -> u64 {
    match k {
        0 => pawn_attackers(1 - c, s),
        1 => knight_attacks(s),
        2 => bishop_attacks(s, occ),
        3 => rook_attacks(s, occ),
        4 => bishop_attacks(s, occ) | rook_attacks(s, occ),
        _ => king_attacks(s),
    }
}

/// Which piece stands on `s`: (colour, kind).
#[inline(always)]
fn piece(b: &BoardBB, s: usize) -> (usize, usize) {
    let c = (b.occ[1] >> s & 1) as usize;
    let p = &b.pieces[c];
    let on = |k: usize| (p[k] >> s & 1) as usize;
    (c, on(1) + 2 * on(2) + 3 * on(3) + 4 * on(4) + 5 * on(5))
}

/// The relations of attackers `from` (squares) on victims `to`, appended to `out`.
#[inline(always)]
fn list(b: &BoardBB, from: u64, mut to: impl FnMut(usize, u64) -> u64, out: &mut Vec<Pair>) {
    let occ = b.occ_all();
    let victims = occ & !(b.pieces[0][5] | b.pieces[1][5]);
    let mut x = from & occ;
    while x != 0 {
        let a = x.trailing_zeros() as usize;
        x &= x - 1;
        let (c, k) = piece(b, a);
        let mut t = to(a, attacks(c, k, a, occ) & victims);
        while t != 0 {
            let v = t.trailing_zeros() as usize;
            t &= t - 1;
            let (cv, kv) = piece(b, v);
            out.push([c as u8, k as u8, a as u8, cv as u8, kv as u8, v as u8]);
        }
    }
}

pub(crate) fn all(b: &BoardBB, out: &mut Vec<Pair>) {
    list(b, !0, |_, t| t, out);
}

/// Squares of `b` whose pieces attack a square of `at` (seen through `occ`).
#[inline(always)]
fn attackers(b: &BoardBB, at: u64, occ: u64) -> u64 {
    let (w, l) = (&b.pieces[0], &b.pieces[1]);
    let mut m = 0;
    let mut x = at;
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        m |= pawn_attackers(0, s) & w[0] | pawn_attackers(1, s) & l[0];
        m |= knight_attacks(s) & (w[1] | l[1]) | king_attacks(s) & (w[5] | l[5]);
        m |= bishop_attacks(s, occ) & (w[2] | w[4] | l[2] | l[4]) | rook_attacks(s, occ) & (w[3] | w[4] | l[3] | l[4]);
    }
    m
}

/// Relations of `old` that `new` lacks, and the reverse.
pub(crate) fn diff(old: &BoardBB, new: &BoardBB, gone: &mut Vec<Pair>, come: &mut Vec<Pair>) {
    let mut at = 0;
    for c in 0..2 {
        for k in 0..6 {
            at |= old.pieces[c][k] ^ new.pieces[c][k];
        }
    }
    let (oo, no) = (old.occ_all(), new.occ_all());
    // Pieces that stand still but may see something new.
    let still = (attackers(old, at, oo) | attackers(new, at, no)) & !at;
    // A standing piece's relations differ where only one board has the victim in sight, or it stands on a changed square.
    let kings = [old, new].map(|b| b.pieces[0][5] | b.pieces[1][5]);
    let sight = |b: &BoardBB, a: usize, occ: u64, kings: u64| {
        let (c, k) = piece(b, a);
        attacks(c, k, a, occ) & occ & !kings
    };
    list(old, still, |a, t| t & (!sight(new, a, no, kings[1]) | at), gone);
    list(new, still, |a, t| t & (!sight(old, a, oo, kings[0]) | at), come);
    list(old, at, |_, t| t, gone);
    list(new, at, |_, t| t, come);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_matches_the_full_lists() {
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        let (mut moves, mut n, mut most, mut changed, mut plies) = (Vec::new(), 0usize, 0usize, 0usize, 0usize);
        for _ in 0..300 {
            let mut b = crate::Board::new();
            b.set_startpos();
            for _ in 0..140 {
                b.generate_legal_moves(false, &mut moves);
                if moves.is_empty() {
                    break;
                }
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let old = b.bb;
                b.make_move(moves[(rng % moves.len() as u64) as usize]);
                let (mut x, mut y, mut g, mut c) = (vec![], vec![], vec![], vec![]);
                all(&old, &mut x);
                all(&b.bb, &mut y);
                diff(&old, &b.bb, &mut g, &mut c);
                n += y.len();
                most = most.max(y.len());
                changed += g.len() + c.len();
                plies += 1;
                let gone: Vec<Pair> = x.iter().filter(|p| !y.contains(p)).copied().collect();
                let mut want: Vec<Pair> = x.iter().filter(|p| !gone.contains(p)).copied().collect();
                // old - gone + come = new, and nothing is listed twice.
                let mut have: Vec<Pair> = x.iter().filter(|p| !g.contains(p)).copied().collect();
                have.extend(&c);
                have.sort();
                want.extend(y.iter().filter(|p| !x.contains(p)));
                want.sort();
                y.sort();
                assert_eq!(want, y);
                assert_eq!(have, y);
                assert!(c.iter().all(|p| g.contains(p) || !x.contains(p)));
            }
        }
        eprintln!("random play: {:.1} relations a position, at most {most}; {:.1} changes a move", n as f64 / plies as f64, changed as f64 / plies as f64);
    }
}

// ---- cost probe (REL_PROBE=full:512, kinds:1536, wide): the work of the inputs, results thrown away ----

pub(crate) struct Probe {
    full: bool,
    s: usize,
    table: Vec<i8>,
    bbs: Vec<BoardBB>,
    acc: Vec<i16>,
    flip: Vec<[u8; 2]>,
    valid: Vec<bool>,
    gone: Vec<Pair>,
    come: Vec<Pair>,
    pub(crate) n: [u64; 6],
}

pub(crate) static mut PROBE: Option<Box<Probe>> = None;
/// 0 off, 1 relations, 2 the attack pass of the first-layer inputs (`wide`).
pub(crate) static mut KIND: u8 = 0;

pub(crate) fn probe_init() {
    let Ok(v) = std::env::var("REL_PROBE") else { return };
    if v == "wide" {
        unsafe { KIND = 2 };
        return;
    }
    let (m, s) = v.split_once(':').unwrap();
    let (full, s) = (m == "full", s.parse::<usize>().unwrap());
    let rows = if full { FULL } else { KINDS };
    let mut x = 1u64;
    let table = (0..rows * s + 64).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x % 5) as i8 - 2 }).collect();
    let p = Probe { full, s, table, bbs: vec![BoardBB::default(); 300], acc: vec![0; 300 * 2 * s + 64], flip: vec![[0; 2]; 300], valid: vec![false; 300], gone: vec![], come: vec![], n: [0; 6] };
    unsafe { PROBE = Some(Box::new(p)); KIND = 1 };
}

#[inline(always)]
pub(crate) fn probe_push(top: usize, bb: &BoardBB) {
    if unsafe { KIND } == 1 {
        #[allow(static_mut_refs)]
        let p = unsafe { PROBE.as_mut().unwrap() };
        p.bbs[top] = *bb;
        p.valid[top] = false;
        p.n[0] += 1;
    }
}

/// dst = src - gone + come, `s` wide, in blocks that stay in registers.
#[inline(never)]
unsafe fn apply(src: *const i16, dst: *mut i16, s: usize, subs: &[*const i8], adds: &[*const i8]) {
    const B: usize = 128;
    for o in (0..s).step_by(B) {
        let mut a: [i16; B] = std::ptr::read_unaligned(src.add(o) as *const [i16; B]);
        for &r in subs {
            let r = &*(r.add(o) as *const [i8; B]);
            for i in 0..B { a[i] = a[i].wrapping_sub(r[i] as i16); }
        }
        for &r in adds {
            let r = &*(r.add(o) as *const [i8; B]);
            for i in 0..B { a[i] = a[i].wrapping_add(r[i] as i16); }
        }
        std::ptr::write_unaligned(dst.add(o) as *mut [i16; B], a);
    }
}

#[inline(always)]
fn prefetch(p: *const i8) {
    #[cfg(target_arch = "x86_64")]
    unsafe { std::arch::x86_64::_mm_prefetch::<{ std::arch::x86_64::_MM_HINT_T0 }>(p) };
    #[cfg(not(target_arch = "x86_64"))]
    let _ = p;
}

#[inline(never)]
pub(crate) fn probe_eval(top: usize, bb: &BoardBB) {
    if unsafe { KIND } == 2 {
        std::hint::black_box(wide(bb));
        return;
    }
    #[allow(static_mut_refs)]
    let p = unsafe { PROBE.as_mut().unwrap() };
    p.n[1] += 1;
    if top == 0 {
        p.bbs[0] = *bb;
        p.valid[0] = false;
    }
    if p.valid[top] { return }
    let s = p.s;
    let flip = [0, 1].map(|c: usize| { let k = bb.pieces[c][5].trailing_zeros() as u8; (if c == 1 { 56 } else { 0 }) ^ if k & 7 >= 4 { 7 } else { 0 } });
    let from = (0..top).rev().take(8).find(|&k| p.valid[k]);
    p.gone.clear();
    p.come.clear();
    let base = from.unwrap_or(usize::MAX);
    let keep = [0, 1].map(|c| from.is_some() && p.flip[base][c] == flip[c]);
    if keep[0] || keep[1] {
        let (o, n) = (p.bbs[base], *bb);
        diff(&o, &n, &mut p.gone, &mut p.come);
        p.n[2] += 1;
        p.n[3] += (p.gone.len() + p.come.len()) as u64;
        p.n[5] += (top - base) as u64;
    }
    let mut full = Vec::new();
    if !(keep[0] && keep[1]) { all(bb, &mut full); p.n[4] += 1 }
    let acc = p.acc.as_mut_ptr();
    for c in 0..2 {
        let ptr = |r: &Pair| {
            let f = flip[c] as usize;
            let i = index(p.full, (r[0] as usize != c) as usize, r[1] as usize, r[2] as usize ^ f, (r[3] as usize != c) as usize, r[4] as usize, r[5] as usize ^ f);
            let q = unsafe { p.table.as_ptr().add(i * s) };
            prefetch(q);
            prefetch(q.wrapping_add(64));
            q
        };
        let mut b = [[std::ptr::null(); MAX]; 2];
        let dst = unsafe { acc.add((top * 2 + c) * s) };
        if keep[c] {
            for (x, r) in b[0].iter_mut().zip(&p.gone) { *x = ptr(r) }
            for (x, r) in b[1].iter_mut().zip(&p.come) { *x = ptr(r) }
            unsafe { apply(acc.add((base * 2 + c) * s), dst, s, &b[0][..p.gone.len()], &b[1][..p.come.len()]) };
        } else {
            for (x, r) in b[1].iter_mut().zip(&full) { *x = ptr(r) }
            unsafe { std::ptr::write_bytes(dst, 0, s); apply(dst, dst, s, &[], &b[1][..full.len()]) };
        }
    }
    p.flip[top] = flip;
    p.valid[top] = true;
}

/// The first-layer inputs (the trainer's `--wide`): the attack pass, the states, the king patterns and the
/// mobility counts, with one 16-lane row added for each.
static WIDE_ROWS: [[i16; 16]; 12800] = [[0; 16]; 12800];
#[inline(never)]
fn wide(b: &BoardBB) -> [i16; 16] {
    let mut z = [0i16; 16];
    let mut add = |f: usize| { let r = std::hint::black_box(&WIDE_ROWS[f]); for i in 0..16 { z[i] = z[i].wrapping_add(r[i]) } };
    let occ = b.occ_all();
    let pawn = |c: usize| { let p = b.pieces[c][0]; const A: u64 = 0x0101010101010101; if c == 0 { (p & !A) << 7 | (p & !(A << 7)) << 9 } else { (p & !A) >> 9 | (p & !(A << 7)) >> 7 } };
    let pawns = [pawn(0), pawn(1)];
    let mut hit = [[0u64; 5]; 2];
    for c in 0..2 {
        hit[c][0] = pawns[c];
        for k in 1..6 {
            let mut x = b.pieces[c][k];
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                let a = attacks(c, k, s, occ);
                hit[c][[0, 1, 1, 2, 3, 4][k]] |= a;
                if k < 5 { add(12544 + c * 128 + (k - 1) * 32 + (a & !b.occ[c] & !pawns[1 - c]).count_ones() as usize) }
            }
        }
    }
    for c in 0..2 {
        let (o, e) = (&hit[c], &hit[1 - c]);
        let nk = o[0] | o[1] | o[2] | o[3];
        let (def, att) = (nk | o[4], e[0] | e[1] | e[2] | e[3] | e[4]);
        let (e1, e2, e3) = (e[0], e[0] | e[1], e[0] | e[1] | e[2]);
        for k in 0..5 {
            let mut x = b.pieces[c][k] & (att | !def);
            while x != 0 {
                let s = x.trailing_zeros() as usize;
                x &= x - 1;
                let on = |m: u64| (m >> s & 1) as usize;
                let a = on(att) * (4 - on(e1) - on(e2) - on(e3));
                let d = on(def) * (2 - on(o[0]));
                add((a * 3 + d) * 768 + c * 384 + k * 64 + s);
            }
        }
        let k = b.pieces[c][5].trailing_zeros() as usize;
        let ring = |m: u64| (((m >> k.saturating_sub(9)) & 7) | ((m >> k.saturating_sub(1)) & 1) << 3 | ((m >> k) & 2) << 3 | ((m >> (k + 7).min(63)) & 7) << 5) as usize;
        add(11520 + c * 512 + ring(att));
        add(11520 + c * 512 + 256 + ring(att & !nk));
    }
    z
}
