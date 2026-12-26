//! Relation inputs (experimental; the trainer's `--rel`, tools/nnue-trainer/src/rel.rs): one feature per
//! pair of pieces (A, V) where A's plain attack set holds V's square and V is no king. A side accumulator
//! per ply holds the sums of the rows; a move changes it by the relations of the pieces that moved, that
//! attack or stop attacking a changed square, and of the sliders whose lines it opens or closes.
use crate::bitboard::{bishop_attacks, rook_attacks, BoardBB, KING_ATTACKS, KNIGHT_ATTACKS, PAWN_ATTACKERS};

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
pub(crate) fn attacks(c: usize, k: usize, s: usize, occ: u64) -> u64 {
    match k {
        0 => PAWN_ATTACKERS[1 - c][s],
        1 => KNIGHT_ATTACKS[s],
        2 => bishop_attacks(s, occ),
        3 => rook_attacks(s, occ),
        4 => bishop_attacks(s, occ) | rook_attacks(s, occ),
        _ => KING_ATTACKS[s],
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

#[cfg(test)]
/// Squares of `b` whose pieces attack a square of `at` (seen through `occ`).
#[inline(always)]
fn attackers(b: &BoardBB, at: u64, occ: u64) -> u64 {
    let (w, l) = (&b.pieces[0], &b.pieces[1]);
    let mut m = 0;
    let mut x = at;
    while x != 0 {
        let s = x.trailing_zeros() as usize;
        x &= x - 1;
        m |= PAWN_ATTACKERS[0][s] & w[0] | PAWN_ATTACKERS[1][s] & l[0];
        m |= KNIGHT_ATTACKS[s] & (w[1] | l[1]) | KING_ATTACKS[s] & (w[5] | l[5]);
        m |= bishop_attacks(s, occ) & (w[2] | w[4] | l[2] | l[4]) | rook_attacks(s, occ) & (w[3] | w[4] | l[3] | l[4]);
    }
    m
}

#[cfg(test)]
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

/// The rows of a net trained with `--rel` (they follow the net in its file): `s` columns each, for the first
/// `s / 2` lanes of each half of the accumulator.
#[derive(Clone)]
pub(crate) struct Rows {
    full: bool,
    s: usize,
    w: Vec<i16>,
}

impl Rows {
    /// From the bytes after the net, by their number: 75,040 rows or 7,680.
    pub(crate) fn from_bytes(b: &[u8]) -> Result<Self, String> {
        let words = b.len() / 2;
        let (full, rows) = if words % FULL == 0 { (true, FULL) } else { (false, KINDS) };
        let s = words / rows;
        if b.len() % 2 != 0 || words % rows != 0 || s == 0 || s % 32 != 0 || s > crate::nnue::H {
            return Err(format!("{} bytes after the net are no relation rows", b.len()));
        }
        Ok(Rows { full, s, w: b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect() })
    }

    /// acc[perspective] += the rows of every relation on the board, built from nothing (for games at fixed nodes).
    pub(crate) fn add(&self, b: &BoardBB, acc: &mut [[i16; crate::nnue::H]; 2]) {
        thread_local!(static LIST: std::cell::RefCell<Vec<Pair>> = const { std::cell::RefCell::new(Vec::new()) });
        LIST.with_borrow_mut(|l| {
            l.clear();
            all(b, l);
            let half = self.s / 2;
            for c in 0..2 {
                let k = b.pieces[c][5].trailing_zeros() as usize;
                let files = if crate::nnue::KING_LAYOUT.mirror && k & 7 >= 4 { 7 } else { 0 };
                let f = files ^ if c == 1 { 56 } else { 0 };
                let (lo, hi) = acc[c].split_at_mut(crate::nnue::H / 2);
                for r in l.iter() {
                    let [ca, ka, a, cv, kv, v] = r.map(|x| x as usize);
                    let i = index(self.full, (ca != c) as usize, ka, a ^ f, (cv != c) as usize, kv, v ^ f);
                    let row = &self.w[i * self.s..(i + 1) * self.s];
                    for (d, w) in [(&mut lo[..half], &row[..half]), (&mut hi[..half], &row[half..])] {
                        for (x, y) in d.iter_mut().zip(w) {
                            *x = x.wrapping_add(*y);
                        }
                    }
                }
            }
        });
    }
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

