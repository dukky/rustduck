//! Pawn-pair inputs (nets trained with `--pawn-pairs R`, docs/pawn-pairs.md): one feature per pair of pawns, of either
//! colour, whose files are at most `R` apart, seen from each perspective like its pieces: its own first rank at the
//! bottom, mirrored with its king. The king buckets do not apply.
//!
//! Their rows go to all `H` neurons and are part of the accumulators, like the pieces' rows: a position whose pawns are
//! those of the one before it costs nothing. When pawns move, are taken or promote, the pairs that went and came are
//! put into the sums first (`Pairs::diff`, `Pairs::apply`), then the pieces' update runs as ever. The refresh table keeps
//! with every entry the pawns whose pairs it holds.
//!
//! In the file of relation rows (`rel`) they follow those, each as two rows of `H / 2`: the neurons that relations feed
//! (the first quarter and the third), then the others. The header's number of rows tells `R`.

use super::{place, prefetch, sum, Extra, Found, Line, COLS, WORDS};
use crate::hugemem::HugeBuf;
use crate::nnue::head::lane;
use crate::nnue::H;
use std::mem::MaybeUninit;

/// Pawns of both sides, by colour.
pub(crate) type Pawns = [u64; 2];
/// A pawn is a number: its square less 8, and 48 more for the other side's.
const PAWNS: usize = 96;
/// Pairs that 16 pawns can form.
const MOST: usize = 120;

/// How many pairs there are with files at most `reach` apart: on one file 15 of either colour and 30 mixed, on two files
/// 36 and 72.
const fn count(reach: usize) -> usize {
    let (mut n, mut d) = (8 * (2 * 15 + 30), 1);
    while d <= reach {
        n += (8 - d) * (2 * 36 + 72);
        d += 1;
    }
    n
}

/// `R` of a file with `rows` rows of `H / 2` behind those of the relations.
pub(super) const fn reach_of(rows: usize) -> Option<usize> {
    let mut r = 1;
    while r < 8 {
        if rows == 2 * count(r) {
            return Some(r);
        }
        r += 1;
    }
    None
}

#[derive(Clone)]
pub(crate) struct Pairs {
    /// `H` bytes a row, for the accumulator's lanes in order, each at its `place`.
    w: HugeBuf<Line>,
    /// Number of each pair, in either order: ascending by the smaller of its two pawns, then by the other.
    row: Box<[[u16; PAWNS]; PAWNS]>,
    /// By square: the squares of the pawns it makes pairs with.
    near: [u64; 64],
}

/// The pairs that went and came, as the bytes of `Pairs::w` their rows start at. Not initialised beyond `n`.
pub(crate) struct Lists {
    of: [[MaybeUninit<u32>; MOST]; 2],
    n: [usize; 2],
}
impl Lists {
    #[inline(always)]
    pub(crate) fn new() -> Self {
        Lists { of: [[const { MaybeUninit::uninit() }; MOST]; 2], n: [0; 2] }
    }
    #[inline(always)]
    fn get(&self, i: usize) -> &[u32] {
        // SAFETY: `Pairs::diff` wrote the first `n[i]`; a `MaybeUninit<u32>` is laid out as a `u32`.
        unsafe { std::slice::from_raw_parts(self.of[i].as_ptr().cast(), self.n[i]) }
    }
}

impl Pairs {
    /// `b`: the file's bytes behind the relation rows. `slot(q)`: the place of the file's pair `q` of neurons in the
    /// engine's order.
    pub(super) fn from_bytes(b: &[u8], slot: impl Fn(usize) -> usize) -> Result<Self, String> {
        let reach = reach_of(b.len() / (H / 2)).ok_or("pawn pairs: not the rows of any file distance")?;
        let near = std::array::from_fn(|s| {
            (8..56).filter(|&t| t != s && (t % 8).abs_diff(s % 8) <= reach).fold(0u64, |m, t| m | 1 << t)
        });
        let (mut row, mut n) = (Box::new([[0u16; PAWNS]; PAWNS]), 0);
        for x in 0..PAWNS {
            for y in x + 1..PAWNS {
                if x % 48 != y % 48 && (x % 8).abs_diff(y % 8) <= reach {
                    (row[x][y], row[y][x]) = (n as u16, n as u16);
                    n += 1;
                }
            }
        }
        assert_eq!(n * H, b.len());
        if b.iter().any(|&x| x as i8 == i8::MIN) {
            return Err("pawn pairs: a value beyond -127 to 127".into());
        }
        // Where each byte of a file's row goes: a quarter of the neurons after the other, first, third, second, fourth.
        let quarter = H / 4;
        let to: Vec<usize> = (0..H)
            .map(|j| {
                let (q, i) = ([0, 2, 1, 3][j / quarter], j % quarter);
                let neuron = q * quarter + i;
                place(lane(neuron / (H / 2) * (H / 2) + slot(neuron % (H / 2))))
            })
            .collect();
        // SAFETY: all-zero is valid.
        let mut w = unsafe { crate::nnue::head::hot_table::<Line>(b.len() / 64) };
        // SAFETY: as many bytes were allocated.
        let bytes = unsafe { std::slice::from_raw_parts_mut(w.as_mut_ptr() as *mut u8, b.len()) };
        for (src, dst) in b.chunks_exact(H).zip(bytes.chunks_exact_mut(H)) {
            for (&x, &p) in src.iter().zip(&to) {
                dst[p] = x ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 };
            }
        }
        Ok(Pairs { w, row, near })
    }

    /// Weight of row `r` for lane `l`.
    #[cfg(test)]
    pub(crate) fn weight(&self, r: usize, l: usize) -> i16 {
        let p = place(l);
        let x = self.w[(r * H + p) / 64].0[p % 64];
        (x ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 }) as i8 as i16
    }

    /// The pairs that go and come between two sets of pawns, for perspective `persp` whose squares are mirrored by
    /// `flip` (0 or 7). Returns whether there are any.
    #[inline(always)]
    pub(crate) fn diff(&self, before: &Pawns, after: &Pawns, persp: usize, flip: u8, l: &mut Lists) -> bool {
        let turn = flip as usize ^ if persp == 1 { 56 } else { 0 };
        let code = |c: usize, s: usize| (s ^ turn) - 8 + if c == persp { 0 } else { 48 };
        let w = self.w.as_ptr() as *const u8;
        let mut now = *before;
        l.n = [0; 2];
        let mut pairs = |now: &Pawns, c: usize, s: usize, list: usize| {
            let of = &self.row[code(c, s)];
            for (d, pawns) in now.iter().enumerate() {
                let mut m = pawns & self.near[s];
                while m != 0 {
                    let at = of[code(d, m.trailing_zeros() as usize)] as usize * H;
                    m &= m - 1;
                    prefetch(w.wrapping_add(at));
                    l.of[list][l.n[list]].write(at as u32);
                    l.n[list] += 1;
                }
            }
        };
        for c in 0..2 {
            let mut gone = before[c] & !after[c];
            while gone != 0 {
                now[c] ^= gone & gone.wrapping_neg();
                pairs(&now, c, gone.trailing_zeros() as usize, 0);
                gone &= gone - 1;
            }
        }
        for c in 0..2 {
            let mut came = after[c] & !before[c];
            while came != 0 {
                pairs(&now, c, came.trailing_zeros() as usize, 1);
                now[c] |= came & came.wrapping_neg();
                came &= came - 1;
            }
        }
        l.n != [0; 2]
    }

    /// `dst = src` less the pairs of `l` that went, plus those that came (wrapping).
    ///
    /// # Safety
    /// `src` and `dst`: `H` values each, 64-byte aligned; they may be the same. `l` is from `diff` of these rows.
    #[inline(always)]
    pub(crate) unsafe fn apply(&self, src: *const i16, dst: *mut i16, l: &Lists) {
        let w = self.w.as_ptr() as *const u8;
        for at in (0..H).step_by(COLS) {
            let found = Found { subs: l.get(0), adds: l.get(1) };
            // SAFETY: per the caller; `COLS` lanes at a time, of rows of `H` bytes.
            unsafe { sum(w.add(at), src.add(at) as *const Extra, dst.add(at) as *mut Extra, found) }
        }
    }

    /// `acc` with the pairs of `before` replaced by those of `after`.
    #[inline(always)]
    pub(crate) fn replace(&self, acc: &mut [i16; H], before: &Pawns, after: &Pawns, persp: usize, flip: u8) {
        let mut l = Lists::new();
        if self.diff(before, after, persp, flip, &mut l) {
            let p = acc.as_mut_ptr();
            assert!(p as usize % 64 == 0);
            // SAFETY: `H` values, aligned.
            unsafe { self.apply(p, p, &l) }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::super::tests::{check, random_file, seal};
    use super::super::ROWS;
    use super::*;
    use crate::nnue::{Accumulator, Network};
    use crate::tt::splitmix64;
    use crate::{Board, Color};
    use std::sync::Arc;

    /// Rows by a definition of its own: a list of all pawns, own first, a2 to h7, and of its pairs in order.
    fn listed(reach: i32) -> Vec<[(bool, i32, i32); 2]> {
        let pawns: Vec<_> = [true, false].into_iter().flat_map(|own| (1..7).flat_map(move |r| (0..8).map(move |f| (own, r as i32, f as i32)))).collect();
        let mut v = Vec::new();
        for (i, a) in pawns.iter().enumerate() {
            v.extend(pawns[i + 1..].iter().filter(|b| (a.1, a.2) != (b.1, b.2) && (a.2 as i32 - b.2 as i32).abs() <= reach).map(|b| [*a, *b]));
        }
        v
    }

    /// For each pawn (its code in `rel`, colour * 8, and square): by square, the pairs it can make there.
    pub(crate) fn by_pawn(rows: &[u8]) -> Vec<(usize, usize, Vec<Vec<usize>>)> {
        let all = listed(reach_of(rows.len() / COLS).unwrap() as i32);
        let mut out = Vec::new();
        for (own, a) in [true, false].into_iter().flat_map(|own| (8..56).map(move |a| (own, a))) {
            let me = (own, a as i32 / 8, a as i32 % 8);
            let mut near = vec![Vec::new(); 64];
            for (r, p) in all.iter().enumerate().filter(|(_, p)| p.contains(&me)) {
                let other = if p[0] == me { p[1] } else { p[0] };
                near[(other.1 * 8 + other.2) as usize].push(r);
            }
            near.retain(|v| !v.is_empty());
            out.push((if own { 0 } else { 8 }, a, near));
        }
        out
    }

    /// The rows of `board` by looking at every pair.
    pub(crate) fn defined(board: &Board, persp: Color, reach: i32) -> Vec<usize> {
        let mirror = board.king_square(persp).unwrap() % 8 >= 4;
        let mut on = Vec::new();
        for s in 0..64u8 {
            if let Some(p) = board.squares[s as usize].filter(|p| p.kind == crate::PieceType::Pawn) {
                let (r, f) = ((s / 8) as i32, (s % 8) as i32);
                on.push((p.color == persp, if persp == Color::White { r } else { 7 - r }, if mirror { 7 - f } else { f }));
            }
        }
        listed(reach).iter().enumerate().filter(|(_, [a, b])| on.contains(a) && on.contains(b)).map(|(i, _)| i).collect()
    }

    /// The embedded net with pseudo-random rows for relations (up to 9) and pawn pairs (up to `most`), as one file.
    pub(crate) fn net_file(reach: usize, most: i64) -> Vec<u8> {
        let net = crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).0;
        let mut rows = random_file(net, 9);
        let mut x = 77;
        rows.extend((0..count(reach) * H).map(|_| ((splitmix64(&mut x) >> 1) as i64 % (2 * most + 1) - most) as i8 as u8));
        rows[8..12].copy_from_slice(&((ROWS + 2 * count(reach)) as u32).to_le_bytes());
        seal(&mut rows, net);
        [net, &rows].concat()
    }

    #[test]
    fn numbers() {
        for reach in 1..8 {
            assert_eq!(listed(reach).len(), count(reach as usize));
            assert_eq!(reach_of(2 * count(reach as usize)), Some(reach as usize));
        }
        assert_eq!((count(1), count(7), reach_of(0)), (1488, 4512, None));
    }

    #[test]
    fn fixture() {
        for line in include_str!("../../scripts/diag/pawn-pairs/fixture.txt").lines() {
            let parts: Vec<&str> = line.split('|').collect();
            let mut board = Board::new();
            board.set_fen(parts[0]);
            for (part, persp) in [(1, board.side_to_move), (2, board.side_to_move.opposite())] {
                let want: Vec<usize> = parts[part].split_whitespace().map(|x| x.parse().unwrap()).collect();
                assert_eq!(defined(&board, persp, 1), want, "{line}");
            }
        }
    }

    /// Weights in their lanes, rows of positions, and updates over random games against sums by the definition.
    #[test]
    fn updates_match_the_definition() {
        let plain = Network::from_bytes(crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).0).unwrap();
        for reach in [1, 2, 7] {
            // Rows of up to 127 for the sums; with small ones the evaluations stay below their limit.
            for most in [127, 3] {
                games(&plain, reach, most);
            }
        }
    }

    fn games(plain: &Network, reach: usize, most: i64) {
        let file = net_file(reach, most);
        let net = Arc::new(Network::from_bytes(&file).unwrap());
        let pairs = net.pairs().expect("pawn pairs");
        let rows = &file[file.len() - count(reach) * H..];
        let (half, quarter) = (H / 2, H / 4);
        for r in [0, 1, 77, count(reach) - 1] {
            for j in 0..H {
                // Left row: the first quarter of each half; right row: the second.
                let neuron = j % half / quarter * half + j / half * quarter + j % quarter;
                assert_eq!(pairs.weight(r, lane(neuron)), rows[r * H + j] as i8 as i16);
            }
        }
        let mut seed = 5;
        let mut random = |n: usize| (splitmix64(&mut seed) >> 1) as usize % n;
        // En passant, promotions, castling, pairs, kings that crossed the middle.
        let mut seen = [0usize; 5];
        let mut moves = Vec::new();
        for game in 0..30 {
            let mut board = Board::new();
            board.set_fen(
                [
                    "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                    "4k3/PPPPPPPP/8/8/8/8/pppppppp/4K3 w - - 0 1",
                    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
                    "4k3/2p1p1p1/8/1P1P1P2/1p1p1p2/8/2P1P1P1/4K3 w - - 0 1",
                    "3k4/pp5p/8/8/8/8/PP5P/4K3 w - - 0 1",
                ][game % 5],
            );
            board.attach_nnue(Some(net.clone()));
            let mut undo = Vec::new();
            for ply in 0..150 {
                board.generate_legal_moves(false, &mut moves);
                if !undo.is_empty() && (moves.is_empty() || random(6) == 0) {
                    let (mv, u) = undo.pop().unwrap();
                    board.undo_move(mv, u);
                } else if moves.is_empty() {
                    break;
                } else {
                    let mut mv = moves[random(moves.len())];
                    if random(2) == 0 {
                        mv = moves.iter().copied().find(|m| m.is_en_passant() || m.is_castle()).unwrap_or(mv);
                    }
                    let king = board.squares[mv.from() as usize].unwrap().kind == crate::PieceType::King;
                    for (n, is) in [mv.is_en_passant(), mv.promotion().is_some(), mv.is_castle(), king && (mv.from() % 8 >= 4) != (mv.to() % 8 >= 4)].into_iter().enumerate() {
                        seen[n] += is as usize;
                    }
                    let u = board.make_move(mv);
                    undo.push((mv, u));
                }
                match random(4) {
                    // Not evaluated: later updates go over several plies.
                    0 | 1 => continue,
                    2 => {
                        check(&net, &board);
                    }
                    _ => {}
                }
                let mut want = Accumulator::refresh(plain, &board);
                for (p, persp) in [Color::White, Color::Black].into_iter().enumerate() {
                    for r in defined(&board, persp, reach as i32) {
                        seen[4] += 1;
                        want.v[p].iter_mut().enumerate().for_each(|(l, v)| *v = v.wrapping_add(pairs.weight(r, l)));
                    }
                }
                assert!(Accumulator::refresh(&net, &board).v == want.v, "from scratch, reach {reach}, game {game}, ply {ply}");
                assert!(board.nnue.as_ref().unwrap().current().v == want.v, "updated, reach {reach}, game {game}, ply {ply}");
                check(&net, &board);
            }
        }
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    }
}
