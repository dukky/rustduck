//! Pawn-pair inputs (nets trained with `--pawn-pairs`, docs/pawn-pairs.md): one feature per pair of pawns, of either
//! colour, on the same file or on neighbouring ones, seen from each perspective like its pieces: its own first rank at
//! the bottom, mirrored with its king. The king buckets do not apply. Two sets are known:
//!
//! - `near`, 906 pairs: those that can still matter to each other. Of one colour: on one file, or at most two ranks
//!   apart on neighbouring files. Of both: those that have not passed each other, each ahead of the other.
//! - `files`, 1,488 pairs: all of them.
//!
//! Their rows go to the `H / 2` neurons that the relations do not feed (the second quarter and the fourth), or to all,
//! and are part of the accumulators, like the pieces' rows: a position whose pawns are those of the one before it costs
//! nothing. When pawns move, are taken or promote, the pairs that went and came are put into the sums first
//! (`Pairs::diff`, `Pairs::apply`), then the pieces' update runs as ever. The refresh table keeps with every entry the
//! pawns whose pairs it holds.
//!
//! In the file of relation rows (`rel`) they follow those, a row of `H / 2` each; or two, first that of the neurons that
//! relations feed. The header's number of rows tells which of the four kinds they are.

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

/// Whether pawns `a` < `b` make a pair of the set `near` or, with `all`, `files`.
const fn counts(a: usize, b: usize, all: bool) -> bool {
    let (ra, rb) = (a % 48 / 8, b % 48 / 8);
    let files = (a % 8).abs_diff(b % 8);
    if files > 1 || a % 48 == b % 48 {
        return false;
    }
    if a / 48 == b / 48 {
        all || files == 0 || ra.abs_diff(rb) <= 2
    } else {
        // `a` is one of our own, which go up.
        all || rb > ra
    }
}
const fn count(all: bool) -> usize {
    let (mut n, mut a) = (0, 0);
    while a < PAWNS {
        let mut b = a + 1;
        while b < PAWNS {
            n += counts(a, b, all) as usize;
            b += 1;
        }
        a += 1;
    }
    n
}
/// Pairs of the sets `near` and `files`.
const PAIRS: [usize; 2] = [count(false), count(true)];

/// Of a file with `rows` rows of `H / 2` behind those of the relations: whether its set is `files`, and whether its
/// pairs go to all neurons.
pub(super) const fn kind_of(rows: usize) -> Option<(bool, bool)> {
    let mut i = 0;
    while i < 4 {
        if rows == PAIRS[i / 2] << (i % 2) {
            return Some((i / 2 == 1, i % 2 == 1));
        }
        i += 1;
    }
    None
}

#[derive(Clone)]
pub(crate) struct Pairs {
    /// The rows, `H - from` bytes each, for the accumulator's lanes in order from `from` on, each at its `place`.
    w: HugeBuf<Line>,
    /// `H / 2` if they go to those neurons only that relations do not feed; 0 also where these are not in one piece.
    from: usize,
    /// Number of each pair, in either order: ascending by the smaller of its two pawns, then by the other.
    row: Box<[[u16; PAWNS]; PAWNS]>,
    /// By square: those of the pawns of its colour that it makes pairs with; a white pawn's black ones; a black one's
    /// white ones.
    near: [[u64; 64]; 3],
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
        let (files, all) = kind_of(b.len() / (H / 2)).ok_or("pawn pairs: not as many rows as any set has")?;
        // As White sees them.
        let near = std::array::from_fn(|k| {
            std::array::from_fn(|s| {
                let on = |t: &usize| match k {
                    _ if !(8..56).contains(&s) => false,
                    0 => counts(s.min(*t) - 8, s.max(*t) - 8, files),
                    1 => counts(s - 8, t - 8 + 48, files),
                    _ => counts(t - 8, s - 8 + 48, files),
                };
                (8..56).filter(on).fold(0u64, |m, t| m | 1 << t)
            })
        });
        let (mut row, mut n) = (Box::new([[0u16; PAWNS]; PAWNS]), 0);
        for x in 0..PAWNS {
            for y in (x + 1..PAWNS).filter(|&y| counts(x, y, files)) {
                (row[x][y], row[y][x]) = (n as u16, n as u16);
                n += 1;
            }
        }
        let width = if all { H } else { H / 2 };
        assert_eq!(n * width, b.len());
        if b.iter().any(|&x| x as i8 == i8::MIN) {
            return Err("pawn pairs: a value beyond -127 to 127".into());
        }
        // Where each byte of a file's row goes: a quarter of the neurons after the other, second and fourth, or first,
        // third, second and fourth.
        let quarter = H / 4;
        let lanes: Vec<usize> = (0..width)
            .map(|j| {
                let (q, i) = ([1, 3, 0, 2, 1, 3][j / quarter + if all { 2 } else { 0 }], j % quarter);
                let neuron = q * quarter + i;
                lane(neuron / (H / 2) * (H / 2) + slot(neuron % (H / 2)))
            })
            .collect();
        let from = if lanes.iter().all(|&l| l >= H / 2) { H / 2 } else { 0 };
        let own = H - from;
        // SAFETY: all-zero is valid.
        let mut w = unsafe { crate::nnue::head::hot_table::<Line>(n * own / 64) };
        // SAFETY: as many bytes were allocated.
        let bytes = unsafe { std::slice::from_raw_parts_mut(w.as_mut_ptr() as *mut u8, n * own) };
        for (src, dst) in b.chunks_exact(width).zip(bytes.chunks_exact_mut(own)) {
            let mut row = [0u8; H];
            for (&x, &l) in src.iter().zip(&lanes) {
                row[l - from] = x;
            }
            for (l, &x) in row[..own].iter().enumerate() {
                dst[place(l)] = x ^ if WORDS && place(l) % 2 == 0 { 0x80 } else { 0 };
            }
        }
        Ok(Pairs { w, from, row, near })
    }

    /// Weight of row `r` for lane `l`.
    #[cfg(test)]
    pub(crate) fn weight(&self, r: usize, l: usize) -> i16 {
        if l < self.from {
            return 0;
        }
        let p = place(l - self.from);
        let x = self.w[(r * (H - self.from) + p) / 64].0[p % 64];
        (x ^ if WORDS && p % 2 == 0 { 0x80 } else { 0 }) as i8 as i16
    }

    /// The pairs that go and come between two sets of pawns, for perspective `persp` whose squares are mirrored by
    /// `flip` (0 or 7). Returns whether there are any.
    #[inline(always)]
    pub(crate) fn diff(&self, before: &Pawns, after: &Pawns, persp: usize, flip: u8, l: &mut Lists) -> bool {
        let turn = flip as usize ^ if persp == 1 { 56 } else { 0 };
        let code = |c: usize, s: usize| (s ^ turn) - 8 + if c == persp { 0 } else { 48 };
        let (w, own) = (self.w.as_ptr() as *const u8, H - self.from);
        let mut now = *before;
        l.n = [0; 2];
        let mut pairs = |now: &Pawns, c: usize, s: usize, list: usize| {
            let of = &self.row[code(c, s)];
            for (d, pawns) in now.iter().enumerate() {
                let mut m = pawns & self.near[if c == d { 0 } else { 1 + c }][s];
                while m != 0 {
                    let at = of[code(d, m.trailing_zeros() as usize)] as usize * own;
                    m &= m - 1;
                    for part in (0..own).step_by(COLS) {
                        prefetch(w.wrapping_add(at + part));
                    }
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
        if src != dst as *const i16 {
            // SAFETY: per the caller.
            unsafe { std::ptr::copy_nonoverlapping(src, dst, self.from) };
        }
        for at in (self.from..H).step_by(COLS) {
            let found = Found { subs: l.get(0), adds: l.get(1) };
            // SAFETY: per the caller; `COLS` lanes at a time, of rows of `H - from` bytes.
            unsafe { sum(w.add(at - self.from), src.add(at) as *const Extra, dst.add(at) as *mut Extra, found) }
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
    fn listed(files: bool) -> Vec<[(bool, i32, i32); 2]> {
        let pawns: Vec<_> = [true, false].into_iter().flat_map(|own| (1..7).flat_map(move |r| (0..8).map(move |f| (own, r as i32, f as i32)))).collect();
        let mut v = Vec::new();
        for (i, a) in pawns.iter().enumerate() {
            v.extend(pawns[i + 1..].iter().filter(|b| {
                let (up, side) = (b.1 - a.1, (b.2 - a.2).abs());
                let same = a.0 == b.0;
                side <= 1 && (up, side) != (0, 0) && (files || same && (side == 0 || up.abs() < 3) || !same && up > 0)
            }).map(|b| [*a, *b]));
        }
        v
    }

    /// For each pawn (its code in `rel`, colour * 8, and square): by square, the pairs it can make there.
    pub(crate) fn by_pawn(rows: usize) -> Vec<(usize, usize, Vec<Vec<usize>>)> {
        let all = listed(kind_of(rows).unwrap().0);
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
    pub(crate) fn defined(board: &Board, persp: Color, files: bool) -> Vec<usize> {
        let mirror = board.king_square(persp).unwrap() % 8 >= 4;
        let mut on = Vec::new();
        for s in 0..64u8 {
            if let Some(p) = board.squares[s as usize].filter(|p| p.kind == crate::PieceType::Pawn) {
                let (r, f) = ((s / 8) as i32, (s % 8) as i32);
                on.push((p.color == persp, if persp == Color::White { r } else { 7 - r }, if mirror { 7 - f } else { f }));
            }
        }
        listed(files).iter().enumerate().filter(|(_, [a, b])| on.contains(a) && on.contains(b)).map(|(i, _)| i).collect()
    }

    /// The embedded net with pseudo-random rows for relations (up to 9) and pawn pairs (up to `most`), as one file.
    pub(crate) fn net_file(files: bool, all: bool, most: i64) -> Vec<u8> {
        let net = crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).0;
        let mut rows = random_file(net, 9);
        let mut x = 77;
        rows.extend((0..PAIRS[files as usize] * if all { H } else { H / 2 }).map(|_| ((splitmix64(&mut x) >> 1) as i64 % (2 * most + 1) - most) as i8 as u8));
        rows[8..12].copy_from_slice(&((ROWS + (PAIRS[files as usize] << all as usize)) as u32).to_le_bytes());
        seal(&mut rows, net);
        [net, &rows].concat()
    }

    #[test]
    fn numbers() {
        assert_eq!((PAIRS, kind_of(0), kind_of(905)), ([906, 1488], None, None));
        for files in [false, true] {
            assert_eq!(listed(files).len(), PAIRS[files as usize]);
            for all in [false, true] {
                assert_eq!(kind_of(PAIRS[files as usize] << all as usize), Some((files, all)));
            }
        }
    }

    #[test]
    fn fixture() {
        for line in include_str!("../../scripts/diag/pawn-pairs/fixture.txt").lines() {
            let parts: Vec<&str> = line.split('|').collect();
            let mut board = Board::new();
            board.set_fen(parts[0]);
            for (part, persp) in [(1, board.side_to_move), (2, board.side_to_move.opposite())] {
                for files in [false, true] {
                    let want: Vec<usize> = parts[part + 2 * files as usize].split_whitespace().map(|x| x.parse().unwrap()).collect();
                    assert_eq!(defined(&board, persp, files), want, "{line}");
                }
            }
        }
    }

    /// Weights in their lanes, rows of positions, and updates over random games against sums by the definition.
    #[test]
    fn updates_match_the_definition() {
        let plain = Network::from_bytes(crate::nnue::split_joined(crate::EMBEDDED_NET_FILE).0).unwrap();
        for (files, all) in [(false, false), (false, true), (true, false), (true, true)] {
            // Rows of up to 127 for the sums; with small ones the evaluations stay below their limit.
            for most in [127, 3] {
                games(&plain, files, all, most);
            }
        }
    }

    fn games(plain: &Network, files: bool, all: bool, most: i64) {
        let file = net_file(files, all, most);
        let (what, width, count) = (format!("files {files}, all {all}"), if all { H } else { H / 2 }, PAIRS[files as usize]);
        let net = Arc::new(Network::from_bytes(&file).unwrap());
        let pairs = net.pairs().expect("pawn pairs");
        let rows = &file[file.len() - count * width..];
        let (half, quarter) = (H / 2, H / 4);
        for r in [0, 1, 77, count - 1] {
            for j in 0..width {
                // Left row: the first quarter of each half; right row: the second.
                let right = !all || j >= half;
                let neuron = j % half / quarter * half + if right { quarter } else { 0 } + j % quarter;
                assert_eq!(pairs.weight(r, lane(neuron)), rows[r * width + j] as i8 as i16);
            }
            assert!(all || (0..quarter).all(|n| pairs.weight(r, lane(n)) == 0 && pairs.weight(r, lane(half + n)) == 0));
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
                    for r in defined(&board, persp, files) {
                        seen[4] += 1;
                        want.v[p].iter_mut().enumerate().for_each(|(l, v)| *v = v.wrapping_add(pairs.weight(r, l)));
                    }
                }
                assert!(Accumulator::refresh(&net, &board).v == want.v, "from scratch, {what}, game {game}, ply {ply}");
                assert!(board.nnue.as_ref().unwrap().current().v == want.v, "updated, {what}, game {game}, ply {ply}");
                check(&net, &board);
            }
        }
        assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
    }
}
