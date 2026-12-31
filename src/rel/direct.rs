//! Pawn pairs that feed the head's first layer directly (nets trained with `--pawns-direct`, docs/pawn-pairs-speed.md): the pairs
//! of `pairs`, set `near`, as the side to move sees them (mirrored with its king), each with one row if the two kings
//! stand on the same half of the board's files, as each side sees them, and another if not: 1,812 rows of `H1` values.
//!
//! Their sum depends on the pawns, the side to move and the two halves only, and is `H1` numbers for any of them: so it
//! is kept with its key in one cache line, and a structure seen lately costs that line and one addition.
//!
//! In the file they follow the relation rows: i16, little-endian, in 1/8192 (multiples of 1/64), in the order of the pairs, those for
//! kings on the same half first.

use super::pairs::{counts, Pawns, PAWNS};
use crate::nnue::head::{H1, HEAD_Q};

const PAIRS: usize = super::pairs::PAIRS[0];
const ROWS: usize = 2 * PAIRS;
/// The file's bytes.
pub(super) const BYTES: usize = 2 * ROWS * H1;
/// Whether this build knows them: the embedded net has them (tests always do).
pub(crate) const ON: bool = super::EMBEDDED.len() == super::HEADER + super::ROWS * super::COLS + BYTES || cfg!(test);

/// Rows are kept as the trainer uses them, in 1/64 like the first layer's other weights, for an input of 1, which is 127
/// (127.002, `Z1_DIV`) there: so sums are exact.
#[inline(always)]
pub(crate) const fn times_input(x: i32) -> i32 {
    (x << 7) - x
}
type Sum = [i16; H1];

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Entry {
    /// The pawns; in their first bytes, which no pawn stands on, the two mirrorings and the side to move.
    key: Pawns,
    sum: Sum,
}

#[derive(Clone)]
pub(crate) struct Direct {
    /// `[own half is the other king's or not][pair]`.
    rows: Box<[[Sum; PAIRS]; 2]>,
    /// Number of each pair, in either order, and by pawn those it makes pairs with, as squares of its own colour and of
    /// the other.
    row: Box<[[u16; PAWNS]; PAWNS]>,
    near: [[u64; 2]; PAWNS],
}

impl Direct {
    pub(super) fn from_bytes(b: &[u8]) -> Self {
        assert_eq!(b.len(), BYTES);
        let mut d = Direct { rows: vec![[[0; H1]; PAIRS]; 2].try_into().unwrap(), row: Box::new([[0; PAWNS]; PAWNS]), near: [[0; 2]; PAWNS] };
        for (i, x) in b.chunks_exact(2).enumerate() {
            let x = i16::from_le_bytes([x[0], x[1]]) as f32 / HEAD_Q * 64.0;
            d.rows[i / H1 / PAIRS][i / H1 % PAIRS][i % H1] = x.round() as i16;
        }
        let mut n = 0;
        for a in 0..PAWNS {
            for b in (a + 1..PAWNS).filter(|&b| counts(a, b, false)) {
                (d.row[a][b], d.row[b][a]) = (n, n);
                n += 1;
                d.near[a][b / 48] |= 1 << (b % 48 + 8);
                d.near[b][a / 48] |= 1 << (a % 48 + 8);
            }
        }
        d
    }

    /// `sum` with the pairs of `now` instead of those of `was`: own pawns first, all as the side to move sees them.
    fn change(&self, sum: &mut Sum, was: Pawns, now: Pawns, half: usize) {
        let rows = &self.rows[half];
        let mut left = was;
        for (away, set) in [(true, was), (false, now)] {
            for c in 0..2 {
                let mut m = set[c] & !(if away { now } else { was })[c];
                while m != 0 {
                    let a = m.trailing_zeros() as usize - 8 + 48 * c;
                    if away {
                        left[c] ^= m & m.wrapping_neg();
                    }
                    for o in 0..2 {
                        let mut x = left[o] & self.near[a][o];
                        while x != 0 {
                            let r = &rows[self.row[a][x.trailing_zeros() as usize - 8 + 48 * o] as usize];
                            for (s, &r) in sum.iter_mut().zip(r) {
                                *s = if away { s.wrapping_sub(r) } else { s.wrapping_add(r) };
                            }
                            x &= x - 1;
                        }
                    }
                    if !away {
                        left[c] ^= m & m.wrapping_neg();
                    }
                    m &= m - 1;
                }
            }
        }
    }
}

/// Entries: 1 MB.
const KEPT: usize = 16384;

/// The sums of the pawn structures seen lately.
pub(crate) struct Cache {
    e: crate::hugemem::HugeBuf<Entry>,
    /// The last new structure by side to move and mirrorings, from which the next one is worked out: pawns as that side
    /// sees them.
    last: Box<[(Pawns, Sum); 8]>,
    at: usize,
}

impl Clone for Cache {
    /// Empty: it fills up again soon.
    fn clone(&self) -> Self {
        Cache::new(!self.e.is_empty())
    }
}

/// Never 0.
#[inline(always)]
fn key(p: &Pawns, flips: [u8; 2], stm: usize) -> Pawns {
    [p[0] | 8 | (stm as u64) << 2 | flips[0] as u64 & 1 | flips[1] as u64 & 2, p[1]]
}

impl Cache {
    pub(crate) fn new(used: bool) -> Self {
        // SAFETY: all-zero is valid; no structure has the key 0.
        Cache { e: unsafe { crate::hugemem::HugeBuf::zeroed(if used { KEPT } else { 0 }) }, last: Box::new([([0; 2], [0; H1]); 8]), at: 0 }
    }

    /// Finds the entry of the pawns `p` for side to move `stm` and starts to load it. `flips`: the mirroring of both
    /// sides (0 or 7).
    #[inline(always)]
    pub(crate) fn request(&mut self, p: &Pawns, flips: [u8; 2], stm: usize) {
        let k = key(p, flips, stm);
        let h = k[0].wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ k[1].wrapping_mul(0xC2B2_AE3D_27D4_EB4F).rotate_left(29);
        self.at = (h.wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 48) as usize % KEPT;
        crate::tt::prefetch_line(&self.e[self.at]);
    }

    /// The sums for what was last requested (the same arguments).
    #[inline(always)]
    pub(crate) fn sums(&mut self, d: &Direct, p: &Pawns, flips: [u8; 2], stm: usize) -> *const Sum {
        let k = key(p, flips, stm);
        let at = self.at;
        if self.e[at].key != k {
            self.work_out(d, p, flips, stm, k);
        }
        &self.e[at].sum
    }

    #[cold]
    #[inline(never)]
    fn work_out(&mut self, d: &Direct, p: &Pawns, flips: [u8; 2], stm: usize, k: Pawns) {
        let turn = |mut x: u64| {
            if stm == 1 {
                x = x.swap_bytes();
            }
            if flips[stm] != 0 {
                x = x.swap_bytes().reverse_bits();
            }
            x
        };
        let now = [turn(p[stm]), turn(p[1 - stm])];
        let (was, sum) = &mut self.last[k[0] as usize & 7];
        d.change(sum, *was, now, (flips[0] != flips[1]) as usize);
        *was = now;
        self.e[self.at] = Entry { key: k, sum: *sum };
    }
}

/// The sum for `b`, not from updates.
#[cfg(test)]
pub(crate) fn from_scratch(d: &Direct, b: &crate::Board) -> Sum {
    let flips = [0, 1].map(|p| if b.bb.pieces[p][5].trailing_zeros() & 7 >= 4 { 7 } else { 0 });
    let mut sum: Sum = [0; H1];
    for r in super::pairs::tests::defined(b, b.side_to_move, false) {
        for (s, &r) in sum.iter_mut().zip(&d.rows[(flips[0] != flips[1]) as usize][r]) {
            *s = s.wrapping_add(r);
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nnue::Network;
    use crate::tt::splitmix64;
    use crate::Board;
    use std::sync::Arc;

    /// The embedded net with rows of up to `most` for the first layer.
    fn net_file(most: i64) -> Vec<u8> {
        let net = crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).0;
        let mut rows = super::super::tests::random_file(net, 9);
        let mut x = 78;
        rows.extend((0..BYTES / 2).flat_map(|_| (((splitmix64(&mut x) >> 1) as i64 % (2 * most + 1) - most) as i16).to_le_bytes()));
        super::super::tests::seal(&mut rows, net);
        [net, &rows].concat()
    }

    /// Sums from the cache over random games against those by the definition, and evaluations against fresh ones.
    #[test]
    fn updates_match_the_definition() {
        let net = Arc::new(Network::from_bytes(&net_file(400)).unwrap());
        let d = net.direct().expect("rows for the first layer");
        let (mut seed, mut moves, mut moved) = (6, Vec::new(), 0);
        let mut random = |n: usize| (splitmix64(&mut seed) >> 1) as usize % n;
        for game in 0..30 {
            let mut b = Board::new();
            b.set_fen(
                ["rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", "r3k2r/pPppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", "4k3/2p1p1p1/8/1P1P1P2/1p1p1p2/8/2P1P1P1/4K3 w - - 0 1"][game % 3],
            );
            b.attach_nnue(Some(net.clone()));
            let mut undo = Vec::new();
            for _ in 0..120 {
                if undo.len() > 1 && random(4) == 0 {
                    let (m, u) = undo.pop().unwrap();
                    b.undo_move(m, u);
                } else {
                    b.generate_legal_moves(false, &mut moves);
                    if moves.is_empty() {
                        break;
                    }
                    let m = moves[random(moves.len())];
                    undo.push((m, b.make_move(m)));
                }
                if random(3) == 0 {
                    continue;
                }
                let st = b.nnue.as_ref().unwrap();
                let got = st.evaluate_board(&b);
                let mut fresh = b.clone();
                fresh.attach_nnue(Some(net.clone()));
                assert_eq!(got, fresh.nnue.as_ref().unwrap().evaluate_board(&fresh));
                let (p, flips, stm) = (crate::rel::pairs::pawns(&b.bb), [0, 1].map(|c| if b.bb.pieces[c][5].trailing_zeros() & 7 >= 4 { 7 } else { 0 }), b.side_to_move as usize);
                let mut c = st.direct.borrow_mut();
                c.request(&p, flips, stm);
                // SAFETY: the entry stays until the next call.
                let sum = unsafe { *c.sums(d, &p, flips, stm) };
                let want = from_scratch(d, &b);
                assert_eq!(sum, want);
                moved += (want != [0; H1]) as usize;
            }
        }
        assert!(moved > 1000);
    }
}
