mod bitboard;
mod book;
mod cycle;
mod datagen;
mod emit;
mod eval;
mod evalcache;
mod eval_params;
mod hugebox;
mod hugemem;
mod movegen;
mod nnue;
#[path = "old/nnue.rs"]
#[allow(dead_code)]
mod onnue;
mod twonets;
mod picklist;
mod psqt;
mod rel;
mod search;
mod syzygy;
mod tt;
mod tune;
mod tunables;
mod uci;

use std::cmp::Reverse;
use std::io::{self, BufRead, Write};
use std::thread;
use std::time::{Duration, Instant};

use book::{build_opening_book, try_book_move, BookEntry};
use eval::eval_for_side;
#[cfg(test)]
use movegen::{generate_pseudo_moves, is_square_attacked_occ};
use movegen::{generate_legal_moves_fused, in_bounds, is_square_attacked, piece_attacks, move_to_uci, parse_square, parse_uci_move};
use search::{build_lmr_table, handle_go};
use tt::{approx_child_hash, board_hash, child_hash, null_move_hash, score_from_tt, score_to_tt, Bound, TransTable, Zobrist};
use uci::{flush_stdout, handle_bench, handle_divide, handle_evalhash, spawn_input_reader, handle_perft, handle_perft_test, handle_position, handle_selftest, handle_setoption};

const MATE_SCORE: i32 = 30_000;
const INF: i32 = 1_000_000;
const MAX_PLY: usize = 128;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum BookStyle {
    Normal,
    Grinder,
    Chaos,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum Color {
    White,
    Black,
}

impl Color {
    fn opposite(self) -> Self {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }
}

/// Marks the block it is called in as rarely run. The compiler moves such a
/// block behind the function's common path, so that path needs fewer taken
/// jumps and fewer cache lines. `std::hint::cold_path` without the newer
/// toolchain it needs: calling a `#[cold]` function has the same effect, and
/// the empty body leaves no code.
#[cold]
#[inline(always)]
fn cold_path() {}

fn color_index(color: Color) -> usize {
    match color {
        Color::White => 0,
        Color::Black => 1,
    }
}

fn square_mask(sq: u8) -> u64 {
    1u64 << sq
}

/// Reference oracle for the ray masks `legal_filter_state` builds from the
/// bitboard ray tables.
#[cfg(test)]
fn ray_mask_inclusive(from: u8, to: u8) -> u64 {
    let ff = (from % 8) as i8;
    let fr = (from / 8) as i8;
    let tf = (to % 8) as i8;
    let tr = (to / 8) as i8;
    let df = tf - ff;
    let dr = tr - fr;

    let (step_f, step_r) = if df == 0 {
        (0, dr.signum())
    } else if dr == 0 {
        (df.signum(), 0)
    } else if df.abs() == dr.abs() {
        (df.signum(), dr.signum())
    } else {
        return 0;
    };

    let mut mask = 0u64;
    let mut f = ff;
    let mut r = fr;
    loop {
        let sq = (r as u8) * 8 + (f as u8);
        mask |= square_mask(sq);
        if f == tf && r == tr {
            break;
        }
        f += step_f;
        r += step_r;
    }
    mask
}

/// Castling-rights bits kept after a move from or to each square: a1, e1, h1,
/// a8, e8, h8 clear the rights tied to them (bits: 1 = K, 2 = Q, 4 = k, 8 = q).
const CASTLE_MASK: [u8; 64] = {
    let mut t = [0xFFu8; 64];
    t[0] = !2;
    t[4] = !(1 | 2);
    t[7] = !1;
    t[56] = !8;
    t[60] = !(4 | 8);
    t[63] = !4;
    t
};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum PieceType {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
struct Piece {
    color: Color,
    kind: PieceType,
}

#[derive(Copy, Clone, Eq, PartialEq)]
#[repr(transparent)]
struct Move(std::num::NonZeroU16);

impl Move {
    /// Pack a legal move into 15 bits plus a set high bit (so the
    /// `NonZeroU16` niche makes `Option<Move>` two bytes): from[0..6],
    /// to[6..12], kind[12..15] = normal / N,B,R,Q promotion / en passant /
    /// castle.
    #[inline(always)]
    fn new(from: u8, to: u8, promotion: Option<PieceType>, is_en_passant: bool, is_castle: bool) -> Self {
        let kind: u16 = match promotion {
            Some(PieceType::Knight) => 1,
            Some(PieceType::Bishop) => 2,
            Some(PieceType::Rook) => 3,
            Some(PieceType::Queen) => 4,
            Some(PieceType::Pawn | PieceType::King) | None => {
                if is_en_passant { 5 } else if is_castle { 6 } else { 0 }
            }
        };
        let bits = 0x8000 | from as u16 | ((to as u16) << 6) | (kind << 12);
        // SAFETY: bit 15 is set, so the value is never zero.
        Move(unsafe { std::num::NonZeroU16::new_unchecked(bits) })
    }

    #[inline(always)]
    fn raw(self) -> u16 {
        self.0.get()
    }

    /// Rebuild from `raw()` output (or any bit pattern with bit 15 set).
    #[inline(always)]
    fn from_raw(bits: u16) -> Self {
        debug_assert!(bits & 0x8000 != 0);
        // SAFETY: bit 15 is set, so the value is never zero.
        Move(unsafe { std::num::NonZeroU16::new_unchecked(bits) })
    }

    #[inline(always)]
    fn from(self) -> u8 {
        (self.0.get() & 0x3f) as u8
    }

    #[inline(always)]
    fn to(self) -> u8 {
        ((self.0.get() >> 6) & 0x3f) as u8
    }

    #[inline(always)]
    fn promotion(self) -> Option<PieceType> {
        match (self.0.get() >> 12) & 7 {
            1 => Some(PieceType::Knight),
            2 => Some(PieceType::Bishop),
            3 => Some(PieceType::Rook),
            4 => Some(PieceType::Queen),
            _ => None,
        }
    }

    #[inline(always)]
    fn is_en_passant(self) -> bool {
        ((self.0.get() >> 12) & 7) == 5
    }

    #[inline(always)]
    fn is_castle(self) -> bool {
        ((self.0.get() >> 12) & 7) == 6
    }
}

impl std::fmt::Debug for Move {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Move")
            .field("from", &self.from())
            .field("to", &self.to())
            .field("promotion", &self.promotion())
            .field("is_en_passant", &self.is_en_passant())
            .field("is_castle", &self.is_castle())
            .finish()
    }
}

/// `Option<Move>` relies on the `NonZeroU16` niche staying two bytes.
const _: () = assert!(std::mem::size_of::<Option<Move>>() == 2);

const NO_SQUARE: u8 = 64;

#[derive(Copy, Clone, Debug)]
struct Undo {
    captured: Option<Piece>,
    captured_sq: u8,
    castling: u8,
    en_passant: u8,
    halfmove_clock: u32,
    fullmove_number: u32,
    moved_piece: Piece,
}

const _: () = assert!(std::mem::size_of::<Undo>() == 16);

#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
struct EvalAcc {
    mg: i32,
    eg: i32,
    phase: i32,
    npm: [i32; 2],
    queens: [i8; 2],
    bishops: [i8; 2],
}

/// Non-pawn material (`search::piece_value` for N/B/R/Q, 0 for P/K) and game
/// phase weight, indexed by `PieceType as usize`.
const ACC_NPM: [i32; 6] = [0, 320, 330, 500, 900, 0];
const ACC_PHASE: [i32; 6] = [0, 1, 1, 2, 4, 0];

impl EvalAcc {
    #[inline]
    fn apply(&mut self, sq: u8, p: Piece, sign: i32) {
        let k = p.kind as usize;
        let rel = if p.color == Color::White { sq } else { sq ^ 56 } as usize;
        let mg = psqt::PSQT_MG[k][rel];
        let eg = psqt::PSQT_EG[k][rel];
        let side_sign = if p.color == Color::White { sign } else { -sign };
        self.mg += side_sign * mg;
        self.eg += side_sign * eg;

        let c = color_index(p.color);
        self.npm[c] += sign * ACC_NPM[k];
        self.phase += sign * ACC_PHASE[k];
        self.queens[c] += sign as i8 * (p.kind == PieceType::Queen) as i8;
        self.bishops[c] += sign as i8 * (p.kind == PieceType::Bishop) as i8;
    }

    /// Same result as `apply(from, p, -1)` then `apply(to, p, 1)`: material
    /// and phase cancel, only the PSQT delta remains (exact integer sums).
    #[inline]
    fn shift(&mut self, from: u8, to: u8, p: Piece) {
        let k = p.kind as usize;
        let (f, t) = if p.color == Color::White {
            (from as usize, to as usize)
        } else {
            ((from ^ 56) as usize, (to ^ 56) as usize)
        };
        let dmg = psqt::PSQT_MG[k][t] - psqt::PSQT_MG[k][f];
        let deg = psqt::PSQT_EG[k][t] - psqt::PSQT_EG[k][f];
        if p.color == Color::White {
            self.mg += dmg;
            self.eg += deg;
        } else {
            self.mg -= dmg;
            self.eg -= deg;
        }
    }
}

#[cfg(test)]
mod eval_acc_tests {
    use super::*;

    const KINDS: [PieceType; 6] = [
        PieceType::Pawn,
        PieceType::Knight,
        PieceType::Bishop,
        PieceType::Rook,
        PieceType::Queen,
        PieceType::King,
    ];

    #[test]
    fn tables_match_piece_value_and_phase() {
        for kind in KINDS {
            let minor_major = !matches!(kind, PieceType::Pawn | PieceType::King);
            let npm = if minor_major { search::piece_value(kind) } else { 0 };
            assert_eq!(ACC_NPM[kind as usize], npm);
            let phase = match kind {
                PieceType::Knight | PieceType::Bishop => 1,
                PieceType::Rook => 2,
                PieceType::Queen => 4,
                _ => 0,
            };
            assert_eq!(ACC_PHASE[kind as usize], phase);
        }
    }

    #[test]
    fn shift_equals_remove_then_add() {
        let base = EvalAcc { mg: 17, eg: -9, phase: 12, npm: [1000, 2000], queens: [1, 1], bishops: [2, 1] };
        for color in [Color::White, Color::Black] {
            for kind in KINDS {
                let p = Piece { color, kind };
                for from in 0..64u8 {
                    for to in 0..64u8 {
                        let mut a = base;
                        a.apply(from, p, -1);
                        a.apply(to, p, 1);
                        let mut b = base;
                        b.shift(from, to, p);
                        assert_eq!(a, b);
                    }
                }
            }
        }
    }

    /// The sums are left alone while a net is attached, live again once it is
    /// detached or forced on, and right at every step from there.
    #[test]
    fn accumulator_is_right_whenever_it_is_live() {
        let net = std::sync::Arc::new(nnue::Network::embedded());
        let mut board = Board::new();
        board.set_fen("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1");
        let (mut seed, mut moves) = (7u64, Vec::new());
        for step in 0..60 {
            match step % 16 {
                0 => board.attach_nnue(Some(net.clone())),
                4 => board.force_hce_live(),
                8 => board.attach_nnue(Some(net.clone())),
                12 => board.attach_nnue(None),
                _ => {}
            }
            assert_eq!(board.hce_live, step % 8 >= 4);
            board.generate_legal_moves(false, &mut moves);
            if moves.is_empty() {
                break;
            }
            for &mv in &moves {
                let before = board.eval_acc;
                let undo = board.make_move(mv);
                assert!(!board.hce_live || board.eval_acc == board.recompute_eval_acc());
                board.undo_move(mv, undo);
                assert_eq!(board.eval_acc, before);
            }
            let mv = moves[(tt::splitmix64(&mut seed) % moves.len() as u64) as usize];
            board.make_move(mv);
        }
    }
}

#[derive(Clone, Eq)]
struct Board {
    squares: [Option<Piece>; 64],
    side_to_move: Color,
    castling: u8,
    en_passant: Option<u8>,
    halfmove_clock: u32,
    fullmove_number: u32,
    white_king_sq: Option<u8>,
    black_king_sq: Option<u8>,
    eval_acc: EvalAcc,
    /// Whether `eval_acc` is kept up to date. Off while a net is attached:
    /// nothing reads the handcrafted eval then. `attach_nnue(None)` rebuilds it.
    hce_live: bool,
    bb: bitboard::BoardBB,
    /// NNUE accumulator stack; `None` (the default) costs one branch per
    /// make/undo and leaves the HCE path untouched.
    nnue: Option<Box<nnue::NnueState>>,
    /// The net before, with accumulators of its own.
    onnue: Option<Box<onnue::NnueState>>,
}

#[derive(Copy, Clone, Debug)]
struct LegalState {
    check_count: usize,
    evasion_mask: u64,
    pinned: u64,
    pin_rays: [u64; 8],
    /// Every square the opponent attacks, if the caller has it at hand and
    /// the king is not in check: it then decides all king moves at once.
    enemy_attacks: Option<u64>,
}

impl LegalState {
    /// Legal destination mask for a non-king piece on `sq`.
    #[inline(always)]
    fn allowed(&self, sq: u8) -> u64 {
        let mut allowed = self.evasion_mask;
        let bit = square_mask(sq);
        if self.pinned & bit != 0 {
            cold_path();
            for &r in &self.pin_rays {
                if r & bit != 0 {
                    allowed &= r;
                    break;
                }
            }
        }
        allowed
    }
}

impl PartialEq for Board {
    fn eq(&self, other: &Self) -> bool {
        self.squares == other.squares
            && self.side_to_move == other.side_to_move
            && self.castling == other.castling
            && self.en_passant == other.en_passant
            && self.halfmove_clock == other.halfmove_clock
            && self.fullmove_number == other.fullmove_number
            && self.white_king_sq == other.white_king_sq
            && self.black_king_sq == other.black_king_sq
    }
}

impl Board {
    fn new() -> Self {
        let mut b = Self {
            squares: [None; 64],
            side_to_move: Color::White,
            castling: 0,
            en_passant: None,
            halfmove_clock: 0,
            fullmove_number: 1,
            white_king_sq: None,
            black_king_sq: None,
            eval_acc: EvalAcc::default(),
            hce_live: true,
            bb: bitboard::BoardBB::default(),
            nnue: None,
            onnue: None,
        };
        b.set_startpos();
        b
    }

    fn acc_add(&mut self, sq: u8, p: Piece) {
        if self.hce_live {
            self.eval_acc.apply(sq, p, 1);
        }
        self.bb.toggle(sq, p);
    }

    fn acc_remove(&mut self, sq: u8, p: Piece) {
        if self.hce_live {
            self.eval_acc.apply(sq, p, -1);
        }
        self.bb.toggle(sq, p);
    }

    /// `acc_remove(from, p)` + `acc_add(to, p)` in one step.
    #[inline]
    fn acc_shift(&mut self, from: u8, to: u8, p: Piece) {
        if self.hce_live {
            self.eval_acc.shift(from, to, p);
        }
        let bits = square_mask(from) | square_mask(to);
        let c = color_index(p.color);
        self.bb.pieces[c][p.kind as usize] ^= bits;
        self.bb.occ[c] ^= bits;
    }

    fn recompute_eval_acc(&self) -> EvalAcc {
        let mut acc = EvalAcc::default();
        for sq in 0..64u8 {
            if let Some(p) = self.squares[sq as usize] {
                acc.apply(sq, p, 1);
            }
        }
        acc
    }

    fn recompute_bb(&self) -> bitboard::BoardBB {
        let mut bb = bitboard::BoardBB::default();
        for sq in 0..64u8 {
            if let Some(p) = self.squares[sq as usize] {
                bb.toggle(sq, p);
            }
        }
        bb
    }

    fn set_startpos(&mut self) {
        self.set_fen("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1");
    }

    fn set_fen(&mut self, fen: &str) {
        self.squares = [None; 64];
        self.castling = 0;
        self.en_passant = None;
        self.halfmove_clock = 0;
        self.fullmove_number = 1;
        self.white_king_sq = None;
        self.black_king_sq = None;

        let parts: Vec<&str> = fen.split_whitespace().collect();
        if parts.len() < 4 {
            self.set_startpos();
            return;
        }

        let mut rank = 7_i32;
        let mut file = 0_i32;
        for ch in parts[0].chars() {
            if ch == '/' {
                rank -= 1;
                file = 0;
                continue;
            }
            if ch.is_ascii_digit() {
                file += ch.to_digit(10).unwrap_or(0) as i32;
                continue;
            }
            let color = if ch.is_ascii_uppercase() {
                Color::White
            } else {
                Color::Black
            };
            let kind = match ch.to_ascii_lowercase() {
                'p' => PieceType::Pawn,
                'n' => PieceType::Knight,
                'b' => PieceType::Bishop,
                'r' => PieceType::Rook,
                'q' => PieceType::Queen,
                'k' => PieceType::King,
                _ => continue,
            };
            if rank >= 0 && rank < 8 && file >= 0 && file < 8 {
                let sq = (rank * 8 + file) as usize;
                self.squares[sq] = Some(Piece { color, kind });
                if kind == PieceType::King {
                    if color == Color::White {
                        self.white_king_sq = Some(sq as u8);
                    } else {
                        self.black_king_sq = Some(sq as u8);
                    }
                }
            }
            file += 1;
        }

        self.side_to_move = if parts[1] == "w" {
            Color::White
        } else {
            Color::Black
        };

        if parts[2].contains('K') {
            self.castling |= 1;
        }
        if parts[2].contains('Q') {
            self.castling |= 2;
        }
        if parts[2].contains('k') {
            self.castling |= 4;
        }
        if parts[2].contains('q') {
            self.castling |= 8;
        }

        if parts[3] != "-" {
            self.en_passant = parse_square(parts[3]);
        }

        if parts.len() >= 5 {
            self.halfmove_clock = parts[4].parse().unwrap_or(0);
        }
        if parts.len() >= 6 {
            self.fullmove_number = parts[5].parse().unwrap_or(1);
        }

        self.eval_acc = self.recompute_eval_acc();
        self.bb = self.recompute_bb();
        // Same rule as make_move: drop an en passant square no pawn may capture
        // on, and one that no double push can have left behind.
        let capturer = self.side_to_move;
        self.en_passant = self.en_passant.filter(|&ep| {
            let (rank, pushed, origin) = match capturer {
                Color::White => (5, ep.wrapping_sub(8), ep.wrapping_add(8)),
                Color::Black => (2, ep.wrapping_add(8), ep.wrapping_sub(8)),
            };
            ep / 8 == rank
                && self.squares[ep as usize].is_none()
                && self.squares[origin as usize].is_none()
                && self.squares[pushed as usize]
                    == Some(Piece { color: capturer.opposite(), kind: PieceType::Pawn })
                && self.ep_capturable(pushed, capturer)
        });
        if let Some(mut st) = self.nnue.take() {
            st.refresh(self);
            self.nnue = Some(st);
        }
        if let Some(mut st) = self.onnue.take() {
            st.refresh(self);
            self.onnue = Some(st);
        }
    }

    /// Attach (refreshing from scratch) or detach the NNUE accumulators.
    fn attach_nnue(&mut self, net: Option<std::sync::Arc<nnue::Network>>) {
        self.hce_live = net.is_none();
        if self.hce_live {
            self.eval_acc = self.recompute_eval_acc();
        }
        let old = self.nnue.take();
        self.nnue = net.map(|n| match old {
            Some(mut st) if st.uses(&n) => {
                st.refresh(self);
                st
            }
            _ => Box::new(nnue::NnueState::new(n, self)),
        });
    }

    /// Attach the nets some use reads, and only those.
    fn attach_both(&mut self, new: std::sync::Arc<nnue::Network>, old: std::sync::Arc<onnue::Network>) {
        let [use_old, use_new] = twonets::active();
        self.attach_nnue(use_new.then_some(new));
        self.hce_live = false;
        let had = self.onnue.take();
        self.onnue = use_old.then(|| match had {
            Some(mut st) if st.uses(&old) => {
                st.refresh(self);
                st
            }
            _ => Box::new(onnue::NnueState::new(old, self)),
        });
    }

    /// A copy of the board for a helper thread. `spare` is the net state that
    /// thread used last time: rebuilt for this position when the net is still
    /// the same, so its large tables are not allocated on every `go`.
    fn clone_with_net_state(&mut self, spare: Option<Box<nnue::NnueState>>) -> Self {
        let own = self.nnue.take();
        let mut copy = self.clone();
        copy.nnue = own.as_ref().map(|own| match spare {
            Some(mut st) if st.same_net(own) => {
                st.refresh(&copy);
                st
            }
            _ => own.clone(),
        });
        self.nnue = own;
        copy
    }

    /// Keep the handcrafted accumulator live with a net attached, for the
    /// commands that read or check both (`evalhash`, `selftest`).
    fn force_hce_live(&mut self) {
        self.hce_live = true;
        self.eval_acc = self.recompute_eval_acc();
    }

    fn king_square(&self, color: Color) -> Option<u8> {
        match color {
            Color::White => self.white_king_sq,
            Color::Black => self.black_king_sq,
        }
    }

    fn is_in_check(&self, color: Color) -> bool {
        if let Some(ksq) = self.king_square(color) {
            is_square_attacked(self, ksq, color.opposite())
        } else {
            false
        }
    }

    /// Checkers and pins for `color`'s king, consumed by the fused legal
    /// generator. A pinned piece's legal targets are the one `pin_rays` entry
    /// containing it (king..pinner inclusive); `pinned` marks those pieces.
    #[inline(always)]
    fn legal_state(&self, color: Color) -> LegalState {
        let mut st = LegalState {
            check_count: 0,
            evasion_mask: u64::MAX,
            pinned: 0,
            pin_rays: [0; 8],
            enemy_attacks: None,
        };
        let Some(king_sq) = self.king_square(color) else {
            return st;
        };
        use crate::bitboard::{BETWEEN, empty_bishop, empty_rook, king_attacks, knight_attacks, pawn_attackers};

        let c = color_index(color);
        let e = 1 - c;
        let bb = &self.bb;
        let k = king_sq as usize;
        let king_bit = square_mask(king_sq);
        let own = bb.occ[c];
        let occ = own | bb.occ[e];

        let mut leapers = (pawn_attackers(e, k) & bb.pieces[e][0])
            | (knight_attacks(k) & bb.pieces[e][1])
            | (king_attacks(k) & bb.pieces[e][5]);
        while leapers != 0 {
            let sq = leapers.trailing_zeros() as u8;
            leapers &= leapers - 1;
            cold_path();
            st.check_count += 1;
            st.evasion_mask = if st.check_count == 1 { square_mask(sq) } else { 0 };
        }

        let diag = bb.pieces[e][2] | bb.pieces[e][4];
        let ortho = bb.pieces[e][3] | bb.pieces[e][4];
        // Enemy sliders on an empty-board line with the king: with nothing
        // between, a checker; with exactly one own piece between, a pin.
        let mut snipers = (empty_bishop(k) & diag) | (empty_rook(k) & ortho);
        let mut slot = 0;
        while snipers != 0 {
            let s = snipers.trailing_zeros() as usize;
            snipers &= snipers - 1;
            let line = BETWEEN[k][s];
            let b = line & occ;
            if b == 0 {
                st.check_count += 1;
                st.evasion_mask = if st.check_count == 1 { line | (1u64 << s) | king_bit } else { 0 };
            } else if b & (b - 1) == 0 && b & own != 0 {
                st.pinned |= b;
                st.pin_rays[slot] = line | (1u64 << s) | king_bit;
                slot += 1;
            }
        }

        st
    }

    #[cfg(test)]
    fn legal_filter_state(&self, color: Color) -> (usize, u64, [u64; 64]) {
        let mut pin_masks = [u64::MAX; 64];
        let mut check_count = 0usize;
        let mut evasion_mask = u64::MAX;
        let Some(king_sq) = self.king_square(color) else {
            return (check_count, evasion_mask, pin_masks);
        };
        use crate::bitboard::{DIAG_RAYS, king_attacks, knight_attacks, ORTHO_RAYS, pawn_attackers};

        let c = color_index(color);
        let e = 1 - c;
        let bb = &self.bb;
        let k = king_sq as usize;
        let king_bit = square_mask(king_sq);
        let own = bb.occ[c];
        let occ = own | bb.occ[e];

        // Leaper checkers: the evasion target is the checker's square.
        let mut leapers = (pawn_attackers(e, k) & bb.pieces[e][0])
            | (knight_attacks(k) & bb.pieces[e][1])
            | (king_attacks(k) & bb.pieces[e][5]);
        while leapers != 0 {
            let sq = leapers.trailing_zeros() as u8;
            leapers &= leapers - 1;
            check_count += 1;
            evasion_mask = if check_count == 1 { square_mask(sq) } else { 0 };
        }

        // Sliders: walk each of the 8 rays from the king. The first piece is
        // either an enemy checker or an own piece that may be pinned by the
        // second piece. Masks run king..slider inclusive (ray_mask_inclusive).
        let diag = bb.pieces[e][2] | bb.pieces[e][4];
        let ortho = bb.pieces[e][3] | bb.pieces[e][4];
        for (rays, sliders) in [(&DIAG_RAYS, diag), (&ORTHO_RAYS, ortho)] {
            if sliders == 0 {
                continue;
            }
            for d in 0..4 {
                let ray = rays[d][k];
                if ray & sliders == 0 {
                    continue;
                }
                let first_of = |b: u64| -> usize {
                    if d < 2 {
                        b.trailing_zeros() as usize
                    } else {
                        63 - b.leading_zeros() as usize
                    }
                };
                let blockers = ray & occ;
                let b1 = first_of(blockers);
                let b1_bit = 1u64 << b1;
                if b1_bit & own == 0 {
                    if b1_bit & sliders != 0 {
                        check_count += 1;
                        evasion_mask = if check_count == 1 {
                            (ray & !rays[d][b1]) | king_bit
                        } else {
                            0
                        };
                    }
                    continue;
                }
                let rest = blockers & rays[d][b1];
                if rest == 0 {
                    continue;
                }
                let b2 = first_of(rest);
                if (1u64 << b2) & sliders != 0 {
                    pin_masks[b1] = (ray & !rays[d][b2]) | king_bit;
                }
            }
        }

        (check_count, evasion_mask, pin_masks)
    }

    /// Whether `capturer` may legally take, en passant, the pawn just
    /// double-pushed to `pushed_to`. Nearly always settled by the first test.
    #[inline(always)]
    fn ep_capturable(&self, pushed_to: u8, capturer: Color) -> bool {
        let pushed = 1u64 << pushed_to;
        let beside = ((pushed & !0x0101_0101_0101_0101) >> 1) | ((pushed & !0x8080_8080_8080_8080) << 1);
        let pawns = self.bb.pieces[color_index(capturer)][0] & beside;
        pawns != 0 && self.ep_legal(pushed_to, capturer, pawns)
    }

    /// Whether one of `pawns`, which stand beside `pushed_to`, can take without
    /// leaving its king attacked.
    #[cold]
    #[inline(never)]
    fn ep_legal(&self, pushed_to: u8, capturer: Color, mut pawns: u64) -> bool {
        use crate::bitboard::{bishop_attacks, rook_attacks, knight_attacks, pawn_attackers};
        let Some(king) = self.king_square(capturer) else { return true };
        let k = king as usize;
        let e = color_index(capturer.opposite());
        let enemy = &self.bb.pieces[e];
        let pushed = 1u64 << pushed_to;
        let target = if capturer == Color::White { pushed << 8 } else { pushed >> 8 };
        if (pawn_attackers(e, k) & enemy[0] & !pushed) | (knight_attacks(k) & enemy[1]) != 0 {
            return false;
        }
        while pawns != 0 {
            let from = pawns & pawns.wrapping_neg();
            pawns ^= from;
            let occ = (self.bb.occ_all() ^ from ^ pushed) | target;
            if (bishop_attacks(k, occ) & (enemy[2] | enemy[4])) | (rook_attacks(k, occ) & (enemy[3] | enemy[4])) == 0 {
                return true;
            }
        }
        false
    }

    fn make_move(&mut self, mv: Move) -> Undo {
        if let Some(mut st) = self.nnue.take() {
            st.push_move(self, mv);
            self.nnue = Some(st);
        }
        if let Some(mut st) = self.onnue.take() {
            st.push_move(self, mv);
            self.onnue = Some(st);
        }
        let moving_piece = self.squares[mv.from() as usize].unwrap();
        let mut captured = self.squares[mv.to() as usize];
        let mut captured_sq = if captured.is_some() { mv.to() } else { NO_SQUARE };

        let undo = Undo {
            captured,
            captured_sq,
            castling: self.castling,
            en_passant: self.en_passant.unwrap_or(NO_SQUARE),
            halfmove_clock: self.halfmove_clock,
            fullmove_number: self.fullmove_number,
            moved_piece: moving_piece,
        };

        if moving_piece.kind == PieceType::Pawn || captured.is_some() {
            self.halfmove_clock = 0;
        } else {
            self.halfmove_clock += 1;
        }

        self.squares[mv.from() as usize] = None;

        if mv.is_en_passant() {
            cold_path();
            let cap_sq = if moving_piece.color == Color::White {
                mv.to() - 8
            } else {
                mv.to() + 8
            };
            captured = self.squares[cap_sq as usize];
            captured_sq = cap_sq;
            if let Some(cp) = captured {
                self.acc_remove(cap_sq, cp);
            }
            self.squares[cap_sq as usize] = None;
        } else if let Some(cp) = captured {
            self.acc_remove(mv.to(), cp);
        }

        let mut placed = moving_piece;
        if let Some(promo) = mv.promotion() {
            cold_path();
            placed.kind = promo;
            self.acc_remove(mv.from(), moving_piece);
            self.acc_add(mv.to(), placed);
        } else {
            self.acc_shift(mv.from(), mv.to(), moving_piece);
        }
        self.squares[mv.to() as usize] = Some(placed);
        if moving_piece.kind == PieceType::King {
            if moving_piece.color == Color::White {
                self.white_king_sq = Some(mv.to());
            } else {
                self.black_king_sq = Some(mv.to());
            }
        }

        if mv.is_castle() {
            cold_path();
            let rook_shift = match mv.to() {
                6 => Some((7u8, 5u8, Color::White)),
                2 => Some((0, 3, Color::White)),
                62 => Some((63, 61, Color::Black)),
                58 => Some((56, 59, Color::Black)),
                _ => None,
            };
            if let Some((rook_from, rook_to, rook_color)) = rook_shift {
                let rook = Piece {
                    color: rook_color,
                    kind: PieceType::Rook,
                };
                self.squares[rook_from as usize] = None;
                self.squares[rook_to as usize] = Some(rook);
                self.acc_shift(rook_from, rook_to, rook);
            }
        }

        self.en_passant = None;
        if moving_piece.kind == PieceType::Pawn {
            let from_rank = mv.from() / 8;
            let to_rank = mv.to() / 8;
            // Only record the square when an enemy pawn can legally take:
            // otherwise keeping it would give the same position two hash
            // keys (1.d4 .. 2.e4 vs 1.e4 .. 2.d4) and hide repetitions and
            // transpositions.
            let double = (moving_piece.color == Color::White && from_rank == 1 && to_rank == 3)
                || (moving_piece.color == Color::Black && from_rank == 6 && to_rank == 4);
            if double && self.ep_capturable(mv.to(), moving_piece.color.opposite()) {
                self.en_passant = Some((mv.from() + mv.to()) / 2);
            }
        }

        // Castling rights: a king or rook leaving its home square, or a capture on a
        // rook's home square, removes the rights tied to it (one table lookup per square).
        self.castling &= CASTLE_MASK[mv.from() as usize] & CASTLE_MASK[mv.to() as usize];

        if self.side_to_move == Color::Black {
            self.fullmove_number += 1;
        }
        self.side_to_move = self.side_to_move.opposite();

        Undo {
            captured,
            captured_sq,
            ..undo
        }
    }

    fn undo_move(&mut self, mv: Move, undo: Undo) {
        if let Some(st) = self.nnue.as_mut() {
            st.pop();
        }
        if let Some(st) = self.onnue.as_mut() {
            st.pop();
        }
        self.side_to_move = self.side_to_move.opposite();
        self.castling = undo.castling;
        self.en_passant = if undo.en_passant == NO_SQUARE { None } else { Some(undo.en_passant) };
        self.halfmove_clock = undo.halfmove_clock;
        self.fullmove_number = undo.fullmove_number;

        if let Some(promo) = mv.promotion() {
            cold_path();
            let mut placed = undo.moved_piece;
            placed.kind = promo;
            self.acc_remove(mv.to(), placed);
            self.acc_add(mv.from(), undo.moved_piece);
        } else {
            self.acc_shift(mv.to(), mv.from(), undo.moved_piece);
        }

        self.squares[mv.to() as usize] = None;
        self.squares[mv.from() as usize] = Some(undo.moved_piece);
        if undo.moved_piece.kind == PieceType::King {
            if undo.moved_piece.color == Color::White {
                self.white_king_sq = Some(mv.from());
            } else {
                self.black_king_sq = Some(mv.from());
            }
        }

        if mv.is_castle() {
            cold_path();
            let rook_shift = match mv.to() {
                6 => Some((7u8, 5u8, Color::White)),
                2 => Some((0, 3, Color::White)),
                62 => Some((63, 61, Color::Black)),
                58 => Some((56, 59, Color::Black)),
                _ => None,
            };
            if let Some((rook_from, rook_to, rook_color)) = rook_shift {
                let rook = Piece {
                    color: rook_color,
                    kind: PieceType::Rook,
                };
                self.squares[rook_to as usize] = None;
                self.squares[rook_from as usize] = Some(rook);
                self.acc_shift(rook_to, rook_from, rook);
            }
        }

        if let Some(cp) = undo.captured {
            if undo.captured_sq != NO_SQUARE {
                self.squares[undo.captured_sq as usize] = Some(cp);
                self.acc_add(undo.captured_sq, cp);
            }
        }
    }

    /// `captures_only` is the quiescence move set: captures (with every
    /// promotion piece) plus non-capturing queen promotions.
    fn generate_legal_moves(&mut self, captures_only: bool, buf: &mut Vec<Move>) {
        self.generate_legal_moves_with(captures_only, None, buf);
    }

    /// `generate_legal_moves` for a caller that already has every square the
    /// opponent attacks (`ThreatMaps::all`). Same moves, same order.
    #[inline]
    fn generate_legal_moves_with(&mut self, captures_only: bool, enemy_attacks: Option<u64>, buf: &mut Vec<Move>) {
        let side = self.side_to_move;
        let mut st = self.legal_state(side);
        if st.check_count == 0 {
            st.enemy_attacks = enemy_attacks;
        }
        // En passant is the one case the pin/check masks cannot decide
        // (both pawns leave the rank), so it keeps the make/undo test, run
        // up front for the at most two candidate pawns.
        let mut ep_legal_from = 0u64;
        if let Some(ep) = self.en_passant {
            cold_path();
            use crate::bitboard::pawn_attackers;
            let c = color_index(side);
            let ep_bit = square_mask(ep);
            let mut pawns = self.bb.pieces[c][0];
            while pawns != 0 {
                let sq = pawns.trailing_zeros() as u8;
                pawns &= pawns - 1;
                if pawn_attackers(1 - c, sq as usize) & ep_bit != 0 {
                    let mv = Move::new(sq, ep, None, true, false);
                    let undo = self.make_move(mv);
                    let legal = !self.is_in_check(side);
                    self.undo_move(mv, undo);
                    if legal {
                        ep_legal_from |= square_mask(sq);
                    }
                }
            }
        }
        generate_legal_moves_fused(self, captures_only, &st, ep_legal_from, buf);
    }

    #[cfg(test)]
    fn generate_legal_moves_reference(&mut self, captures_only: bool, buf: &mut Vec<Move>) {
        let side = self.side_to_move;
        let (check_count, evasion_mask, pin_masks) = self.legal_filter_state(side);
        generate_pseudo_moves(self, captures_only, buf);
        let enemy = side.opposite();
        // King destinations are tested with the king lifted off the board so
        // sliders x-ray through its origin square: no make/undo needed.
        let king_sq = self.king_square(side);
        let occ_no_king = match king_sq {
            Some(k) => self.bb.occ_all() & !square_mask(k),
            None => self.bb.occ_all(),
        };
        // Filter in-place: write index tracks legal moves kept
        let mut write = 0usize;
        for read in 0..buf.len() {
            let mv = buf[read];
            if Some(mv.from()) == king_sq {
                if is_square_attacked_occ(self, mv.to(), enemy, occ_no_king) {
                    continue;
                }
            } else if mv.is_en_passant() {
                let undo = self.make_move(mv);
                let legal = !self.is_in_check(side);
                self.undo_move(mv, undo);
                if !legal {
                    continue;
                }
            } else {
                if check_count >= 2 {
                    continue;
                }
                if check_count == 1 && (evasion_mask & square_mask(mv.to())) == 0 {
                    continue;
                }
                let pin_mask = pin_masks[mv.from() as usize];
                if pin_mask != u64::MAX && (pin_mask & square_mask(mv.to())) == 0 {
                    continue;
                }
            }
            buf[write] = mv;
            write += 1;
        }
        buf.truncate(write);
    }
}

/// Butterfly history, [side][from attacked][to attacked][from][to]: the two
/// threat bits say whether the opponent attacks the from/to square.
/// The history tables store i16: gravity (`search::apply_gravity`) bounds
/// every entry to +-HISTORY_MAX = 16384, so i16 holds them exactly and the
/// tables take half the cache (the continuation table is 1 MB, not 2).
type HistoryTable = [[[[[i16; 64]; 64]; 2]; 2]; 2];
type CounterMoveTable = [[[Option<Move>; 64]; 64]; 2];
/// Continuation history: [previous move's piece (12) * 64 + its to-square][moving
/// kind (6)][to-square]. The side to move is implied by the previous piece's colour.
/// 590 KB in all; one node scores its quiets from one 768-byte row.
type ContinuationHistoryTable = [[[i16; 64]; 6]; 768];
/// Capture history, [side][moving piece kind][to][victim kind].
type CaptureHistoryTable = [[[[i16; 6]; 64]; 6]; 2];

#[derive(Clone, Copy)]
#[cfg_attr(test, derive(Debug, PartialEq))]
struct SearchParams {
    futility_margin_d1: i32,
    reverse_futility_margin_d1: i32,
    reverse_futility_margin_d2: i32,
    reverse_futility_margin_d3: i32,
    // Null-move reduction, 1/1024 ply: base, and per ply of depth.
    null_reduction_base_1024: i32,
    null_reduction_depth_1024: i32,
    // Index quiet history by whether the from/to squares are attacked.
    threat_history: bool,
    // Ordering bonus for a quiet that moves a piece attacked by a lesser
    // piece to a square no lesser piece attacks (0 = off).
    threat_escape_bonus: i32,
    lmp_limit_d1: usize,
    // LMR adjustments by node type: + at expected cut nodes (1/1024 ply), - at PV nodes (plies).
    lmr_cut_node_1024: i32,
    lmr_pv_node: i32,
    lmp_limit_d2: usize,
    // Plies the TT move loses when not singular but its TT score is >= beta.
    se_negative_extension: i32,
    lmp_limit_d3: usize,
    lmr_min_depth: i32,
    // Extra LMR plies for quiets at nodes whose static eval is not improving.
    lmr_not_improving: i32,
    lmr_min_move_index: usize,
    lmr_extra_depth: i32,
    lmr_extra_move_index: usize,
    // Node-fraction time management, see NODE_TM_MIN_DEPTH in search.rs.
    node_tm_base: u64,
    node_tm_scale: u64,
    // Base soft-time allocation in percent (TmBasePct, search.rs clock_limits);
    // 100 = the old time/movestogo + increment.
    tm_base_pct: u64,
    // Soft-budget response to the effective clock gap, in percent.
    tm_opponent_clock_pct: i32,
    // Static eval * (rule50_div - halfmove clock) / rule50_div (search.rs scale_static_eval).
    rule50_div: i32,
}

impl Default for SearchParams {
    fn default() -> Self {
        Self {
            futility_margin_d1: 74,
            reverse_futility_margin_d1: 43,
            reverse_futility_margin_d2: 94,
            reverse_futility_margin_d3: 235,
            null_reduction_base_1024: 4704,
            null_reduction_depth_1024: 259,
            threat_history: true,
            threat_escape_bonus: 8085,
            lmp_limit_d1: 6,
            lmr_cut_node_1024: 2240,
            lmr_pv_node: 0,
            se_negative_extension: 1,
            lmp_limit_d2: 9,
            lmp_limit_d3: 13,
            lmr_min_depth: 3,
            lmr_not_improving: 0,
            lmr_min_move_index: 3,
            lmr_extra_depth: 5,
            lmr_extra_move_index: 7,
            node_tm_base: 160,
            node_tm_scale: 75,
            tm_base_pct: 131,
            tm_opponent_clock_pct: 29,
            rule50_div: 180,
        }
    }
}

struct EngineState {
    zobrist: Zobrist,
    tt: TransTable,
    eval_cache: evalcache::EvalCache,
    history: HistoryTable,
    counter_moves: CounterMoveTable,
    continuation_history: ContinuationHistoryTable,
    capture_history: CaptureHistoryTable,
    /// Quiet history per pawn-structure slot (`search::pawn_slot`), piece and destination.
    pawn_history: hugebox::HugeBox<[[[i16; 64]; 12]; search::PAWN_HIST_SLOTS]>,
    /// One per net: each learns the error of its own net only.
    corr: [hugebox::HugeBox<search::CorrectionHistory>; 2],
    old_net: std::sync::Arc<onnue::Network>,
    search_params: SearchParams,
    lmr_table: [[i32; 64]; 64],
    searches_since_decay: u8,
    threads: usize,
    hash_mb: usize,
    opening_book: Vec<BookEntry>,
    own_book: bool,
    book_style: BookStyle,
    book_file: Option<String>,
    position_history: Vec<u64>,
    last_search_nodes: u64,
    move_overhead: u64,
    /// Net loaded from `EvalFile`; `UseNNUE` selects whether search uses it.
    nnue_net: Option<std::sync::Arc<nnue::Network>>,
    use_nnue: bool,
    /// `FtStore`: the layout of the net's feature weights in memory:
    /// `nnue::FT_AUTO` (the default: i8 when every weight fits, else i8x4
    /// when every weight is a multiple of 4 whose quarter fits, else i10 when
    /// every weight is in [-512, 511] on CPUs where it pays (`i10_auto`), else i16),
    /// `ROW_I16`, `ROW_I8`, `ROW_I8X4` or `ROW_I10` (overrides for A/B tests).
    ft_store: u8,
    /// Syzygy tables from `SyzygyPath` (None = off, the default).
    syzygy: Option<std::sync::Arc<syzygy::Tablebases>>,
    /// Largest piece count probed in search (`SyzygyProbeLimit`).
    syzygy_probe_limit: u32,
    /// Lazy SMP helper threads' state (Threads - 1 of them, created by the
    /// first multi-threaded `go`). Each keeps its own history, killers, eval
    /// cache and correction history across searches; only `tt` is shared.
    helpers: Vec<hugebox::HugeBox<EngineState>>,
    /// A helper's net state between searches (see `clone_with_net_state`).
    net_state: Option<Box<nnue::NnueState>>,
}

/// The current net (`net/nnue.bin`), embedded so the engine is NNUE by
/// default. Its shape, training data and recipe are recorded in
/// `net/experiments.jsonl` (the row whose branch matches the last net merge);
/// don't restate them here, they change with every generation.
/// The file as committed: plain i16 or the compact 8-bit form
/// (`nnue::unpack_i8`); `EMBEDDED_NET` is always the plain i16 bytes (without relation rows, `crate::rel`).
pub(crate) const EMBEDDED_NET_FILE: &[u8] = include_bytes!("../net/nnue.bin");

pub(crate) const OLD_NET_FILE: &[u8] = include_bytes!("../net/old.bin");

/// The embedded net as plain little-endian i16 bytes (unpacked once if the
/// file is in the compact 8-bit form). The engine itself decodes
/// `EMBEDDED_NET_FILE` directly (`Network::embedded`); this copy is only
/// built for code that needs the plain bytes (tests, tools).
#[cfg(test)]
pub(crate) static EMBEDDED_NET: EmbeddedNet = EmbeddedNet;

#[cfg(test)]
pub(crate) struct EmbeddedNet;

#[cfg(test)]
impl std::ops::Deref for EmbeddedNet {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        static PLAIN: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        let net = nnue::split_joined(EMBEDDED_NET_FILE).0;
        match nnue::unpack_i8(net) {
            None => net,
            Some(_) => PLAIN.get_or_init(|| nnue::unpack_i8(net).unwrap().expect("embedded 8-bit net")),
        }
    }
}

impl EngineState {
    fn new() -> Self {
        let hash_mb = 256; // CCRL's requested default (256 MB hash, 1 thread)
        let zobrist = Zobrist::new();
        let book_style = BookStyle::Normal;
        let opening_book = build_opening_book(&zobrist, book_style, None);
        // Where 2 MB pages are scarce (`hugemem`), the first tables get them:
        // the net and the eval cache come before the bigger hash table.
        let nnue_net = Some(std::sync::Arc::new(nnue::Network::embedded()));
        let eval_cache = evalcache::EvalCache::new();
        Self {
            zobrist,
            tt: TransTable::new(hash_mb),
            eval_cache,
            history: [[[[[0; 64]; 64]; 2]; 2]; 2],
            counter_moves: [[[None; 64]; 64]; 2],
            continuation_history: [[[0; 64]; 6]; 768],
            capture_history: [[[[0; 6]; 64]; 6]; 2],
            // SAFETY: all-zero is a valid table of integers.
            pawn_history: unsafe { hugebox::HugeBox::zeroed() },
            corr: [search::CorrectionHistory::new_boxed(), search::CorrectionHistory::new_boxed()],
            old_net: std::sync::Arc::new(onnue::Network::embedded()),
            search_params: SearchParams::default(),
            lmr_table: build_lmr_table(),
            searches_since_decay: 0,
            threads: 1,
            hash_mb,
            opening_book,
            // CCRL and most testers use their own opening books; an engine
            // book left on by default can be measured instead of the engine.
            own_book: false,
            book_style,
            book_file: None,
            position_history: Vec::new(),
            last_search_nodes: 0,
            move_overhead: 10,
            nnue_net,
            use_nnue: true,
            ft_store: nnue::FT_AUTO,
            syzygy: None,
            syzygy_probe_limit: 5,
            helpers: Vec::new(),
            net_state: None,
        }
    }

    /// The net search should evaluate with, if NNUE is enabled and loaded.
    fn active_net(&self) -> Option<std::sync::Arc<nnue::Network>> {
        if self.use_nnue {
            self.nnue_net.clone()
        } else {
            None
        }
    }

    /// `Hash` is the total for all threads: helpers share this one table.
    fn set_hash(&mut self, mb: usize) {
        self.hash_mb = mb.clamp(1, 2048);
        // Release every handle on the old table before allocating the new
        // one, so the two never coexist (helpers hold handles too).
        self.helpers.clear();
        self.tt = TransTable::new(1);
        self.tt = TransTable::new(self.hash_mb);
    }

    fn set_threads(&mut self, threads: usize) {
        self.threads = threads.clamp(1, 32);
        self.helpers.truncate(self.threads - 1);
    }

    fn clear_for_new_game(&mut self) {
        self.tt.clear();
        self.clear_thread_tables();
        for h in self.helpers.iter_mut() {
            h.clear_thread_tables();
        }
        self.position_history.clear();
    }

    /// The per-thread search state (everything but the shared TT).
    fn clear_thread_tables(&mut self) {
        self.eval_cache.clear();
        self.history = [[[[[0; 64]; 64]; 2]; 2]; 2];
        self.counter_moves = [[[None; 64]; 64]; 2];
        self.continuation_history = [[[0; 64]; 6]; 768];
        self.pawn_history.iter_mut().for_each(|s| *s = [[0; 64]; 12]);
        self.capture_history = [[[[0; 6]; 64]; 6]; 2];
        self.corr.iter_mut().for_each(|c| c.clear());
        self.searches_since_decay = 0;
    }

    fn set_book_style(&mut self, style: BookStyle) {
        self.book_style = style;
        self.reload_opening_book();
    }

    fn set_book_file(&mut self, path: Option<String>) {
        self.book_file = path;
        self.reload_opening_book();
    }

    fn reload_opening_book(&mut self) {
        self.opening_book = build_opening_book(
            &self.zobrist,
            self.book_style,
            self.book_file.as_deref(),
        );
    }

    // Ages history between moves. Gravity already bounds magnitude; this
    // only fades stale entries that are no longer being updated.
    // Halves every entry once; walked in memory order (the 2 MB
    // continuation table used to be strided, ~4% of a 5000-node search).
    fn decay_history(&mut self) {
        let history = self.history.as_flattened_mut().as_flattened_mut().as_flattened_mut().as_flattened_mut();
        let cont = self.continuation_history.as_flattened_mut().as_flattened_mut();
        for e in history.iter_mut() {
            *e /= 2;
        }
        for e in cont.iter_mut() {
            *e /= 2;
        }
        for e in self.capture_history.as_flattened_mut().as_flattened_mut().as_flattened_mut() {
            *e /= 2;
        }
    }

    fn prepare_for_search(&mut self) {
        self.tt.new_search();
        self.tick_history_decay();
    }

    fn tick_history_decay(&mut self) {
        self.searches_since_decay = self.searches_since_decay.saturating_add(1);
        if self.searches_since_decay >= 4 {
            self.decay_history();
            self.searches_since_decay = 0;
        }
    }

    /// A new Lazy SMP helper: shares the TT, starts from this thread's
    /// history and correction tables, and has its own (empty) eval cache.
    fn helper_clone(&self) -> Self {
        Self {
            zobrist: self.zobrist.clone(),
            tt: self.tt.clone(),
            eval_cache: evalcache::EvalCache::new(),
            history: self.history,
            counter_moves: self.counter_moves,
            continuation_history: self.continuation_history,
            capture_history: self.capture_history,
            pawn_history: self.pawn_history.clone(),
            corr: self.corr.clone(),
            old_net: self.old_net.clone(),
            search_params: self.search_params,
            lmr_table: self.lmr_table,
            searches_since_decay: 0,
            threads: 1,
            hash_mb: self.hash_mb,
            opening_book: Vec::new(),
            own_book: false,
            book_style: self.book_style,
            book_file: self.book_file.clone(),
            position_history: self.position_history.clone(),
            last_search_nodes: 0,
            move_overhead: self.move_overhead,
            nnue_net: self.nnue_net.clone(),
            use_nnue: self.use_nnue,
            ft_store: self.ft_store,
            syzygy: self.syzygy.clone(),
            syzygy_probe_limit: self.syzygy_probe_limit,
            helpers: Vec::new(),
            net_state: None,
        }
    }

    /// Bring a helper up to date with options changed since it was made.
    /// Options that invalidate cached evals (EvalFile, UseNNUE) drop the
    /// helpers instead, and Hash replaces the table (and drops them too).
    fn sync_helper(&self, h: &mut Self) {
        h.tt = self.tt.clone();
        h.search_params = self.search_params;
        h.lmr_table = self.lmr_table;
        h.hash_mb = self.hash_mb;
        h.position_history.clone_from(&self.position_history);
        h.move_overhead = self.move_overhead;
        h.nnue_net = self.nnue_net.clone();
        h.use_nnue = self.use_nnue;
        h.syzygy = self.syzygy.clone();
        h.syzygy_probe_limit = self.syzygy_probe_limit;
    }
}

/// Reads the developer/test environment variable `RUSTDUCK_<name>`, falling
/// back to its pre-rename spelling `RUSTFISH_<name>` (kept for one release).
#[cfg_attr(not(target_arch = "x86_64"), allow(dead_code))] // only x86 kernels read it outside tests
pub(crate) fn env_var(name: &str) -> Result<String, std::env::VarError> {
    std::env::var(format!("RUSTDUCK_{name}")).or_else(|_| std::env::var(format!("RUSTFISH_{name}")))
}

/// Single-threaded search runs on the thread that reads commands, so give it
/// the same 8 MB stack the Lazy SMP workers get. Linux and macOS give the
/// main thread 8 MB, but Windows gives it only 1 MB, which deep searches
/// overflow; running the loop on our own thread makes every build (including
/// a plain `cargo build` on Windows) behave the same.
fn main() {
    let uci = thread::Builder::new().name("uci".into()).stack_size(8 * 1024 * 1024).spawn(uci_main).expect("spawn the UCI thread");
    if uci.join().is_err() {
        std::process::exit(101);
    }
}

/// The option lines `uci` prints. The tuning options (`tune`) take their
/// defaults from `SearchParams::default()`; `options_print_the_values_in_use`
/// holds the ones written out here to what the engine starts with.
fn uci_options(tune: bool) -> String {
    let mut out = String::from(concat!(
        "option name Hash type spin default 256 min 1 max 2048\n",
        "option name Threads type spin default 1 min 1 max 32\n",
        "option name Clear Hash type button\n",
        "option name Move Overhead type spin default 10 min 0 max 5000\n",
        "option name OwnBook type check default false\n",
        "option name BookStyle type combo default normal var normal var grinder var chaos\n",
        "option name BookFile type string default\n",
        "option name EvalFile type string default\n",
        "option name UseNNUE type check default true\n",
        "option name Uses type string default 111111\n",
        "option name CorrMode type spin default 0 min 0 max 2\n",
        "option name Stranger type spin default 0 min 0 max 1\n",
        "option name BothNets type spin default 0 min 0 max 1\n",
        "option name Dump type spin default 0 min 0 max 1000000000\n",
        "option name FtStore type combo default auto var auto var i16 var i8 var i8x4 var i10\n",
        "option name SyzygyPath type string default <empty>\n",
        "option name SyzygyProbeLimit type spin default 5 min 0 max 7\n",
    ));
    // Search and time-management tuning: listed only in SPSA builds
    // (`--features tune`) so GUI users do not change them; `setoption`
    // still accepts them in every build (scripts, tests).
    if tune {
        let p = SearchParams::default();
        let mut add = |name: &str, kind: &str, default: String, range: &str| {
            out += &format!("option name {name} type {kind} default {default}{range}\n");
        };
        add("FutilityMarginD1", "spin", p.futility_margin_d1.to_string(), " min 0 max 500");
        add("ReverseFutilityMarginD1", "spin", p.reverse_futility_margin_d1.to_string(), " min 0 max 500");
        add("ReverseFutilityMarginD2", "spin", p.reverse_futility_margin_d2.to_string(), " min 0 max 700");
        add("ReverseFutilityMarginD3", "spin", p.reverse_futility_margin_d3.to_string(), " min 0 max 900");
        add("NmpBase1024", "spin", p.null_reduction_base_1024.to_string(), " min 1024 max 7168");
        add("ThreatHistory", "check", p.threat_history.to_string(), "");
        add("ThreatEscapeBonus", "spin", p.threat_escape_bonus.to_string(), " min 0 max 30000");
        add("NmpDepthMul1024", "spin", p.null_reduction_depth_1024.to_string(), " min 64 max 640");
        add("LmpLimitD1", "spin", p.lmp_limit_d1.to_string(), " min 0 max 24");
        add("LmrCutNode1024", "spin", p.lmr_cut_node_1024.to_string(), " min 0 max 4096");
        add("LmrPvNode", "spin", p.lmr_pv_node.to_string(), " min 0 max 4");
        add("SeNegativeExtension", "spin", p.se_negative_extension.to_string(), " min 0 max 3");
        add("LmpLimitD2", "spin", p.lmp_limit_d2.to_string(), " min 0 max 32");
        add("LmpLimitD3", "spin", p.lmp_limit_d3.to_string(), " min 0 max 40");
        add("LmrMinDepth", "spin", p.lmr_min_depth.to_string(), " min 1 max 12");
        add("LmrNotImproving", "spin", p.lmr_not_improving.to_string(), " min 0 max 3");
        add("LmrMinMoveIndex", "spin", p.lmr_min_move_index.to_string(), " min 1 max 24");
        add("LmrExtraDepth", "spin", p.lmr_extra_depth.to_string(), " min 1 max 16");
        add("LmrExtraMoveIndex", "spin", p.lmr_extra_move_index.to_string(), " min 1 max 32");
        add("NodeTmBase", "spin", p.node_tm_base.to_string(), " min 110 max 300");
        add("NodeTmScale", "spin", p.node_tm_scale.to_string(), " min 50 max 300");
        add("TmBasePct", "spin", p.tm_base_pct.to_string(), " min 50 max 200");
        add("TmOpponentClockPct", "spin", p.tm_opponent_clock_pct.to_string(), " min -50 max 50");
        add("Rule50Div", "spin", p.rule50_div.to_string(), " min 101 max 2000");
        out += &tunables::uci_options();
    }
    out
}

fn uci_main() {
    let input = spawn_input_reader();
    let mut board = Board::new();
    board.set_startpos();
    let mut engine = hugebox::HugeBox::new(EngineState::new());
    // Counts `go` commands in the same order the reader numbered them.
    let mut go_seq = 0u64;

    for line in input {
        let cmd = line.trim();
        if cmd.is_empty() {
            continue;
        }

        if cmd == "uci" {
            // "1.0" rather than "1.0.0" when the patch is 0 (rating lists use name + version).
            let version = if env!("CARGO_PKG_VERSION_PATCH") == "0" {
                concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"))
            } else {
                env!("CARGO_PKG_VERSION")
            };
            println!("id name Rustduck {version}");
            println!("id author dukky");
            print!("{}", uci_options(cfg!(feature = "tune")));
            println!("uciok");
            flush_stdout();
            continue;
        }
        if cmd == "isready" {
            if let Some(line) = hugemem::report_change() {
                println!("info string {line}");
            }
            println!("readyok");
            flush_stdout();
            continue;
        }
        if cmd == "ucinewgame" {
            board.set_startpos();
            engine.clear_for_new_game();
            continue;
        }
        if cmd.starts_with("setoption") {
            handle_setoption(cmd, &mut engine);
            continue;
        }
        if cmd.starts_with("position") {
            handle_position(cmd, &mut board, &mut engine);
            continue;
        }
        if cmd == "go" || cmd.starts_with("go ") {
            go_seq += 1;
            search::ACTIVE_GO.store(go_seq, std::sync::atomic::Ordering::SeqCst);
            search::GO_STARTED.store(go_seq, std::sync::atomic::Ordering::SeqCst);
            let best = handle_go(cmd, &mut board, &mut engine);
            search::ACTIVE_GO.store(0, std::sync::atomic::Ordering::SeqCst);
            println!("bestmove {}", best.unwrap_or_else(|| "0000".to_string()));
            flush_stdout();
            continue;
        }
        if cmd == "perfttest" {
            handle_perft_test(&mut board);
            continue;
        }
        if cmd.starts_with("perft") {
            handle_perft(cmd, &mut board);
            continue;
        }
        if cmd.starts_with("divide") {
            handle_divide(cmd, &mut board);
            continue;
        }
        if cmd.starts_with("selftest") {
            handle_selftest(cmd, &mut board);
            continue;
        }
        if cmd.starts_with("datagen ") {
            datagen::handle_datagen(cmd);
            continue;
        }
        if cmd.starts_with("extract ") {
            tune::handle_extract(cmd);
            continue;
        }
        if cmd.starts_with("tune ") {
            tune::handle_tune(cmd);
            continue;
        }
        if cmd.starts_with("evalhash") {
            handle_evalhash(cmd, &mut board, engine.active_net());
            continue;
        }
        if cmd == "tbprobe" {
            syzygy::handle_tbprobe(&mut board, &engine);
            continue;
        }
        if cmd.starts_with("bench") {
            handle_bench(cmd, &mut board, &mut engine);
            continue;
        }
        if cmd == "quit" {
            break;
        }
        if cmd == "stop" {
            continue;
        }
    }
}

#[cfg(test)]
mod legal_filter_tests {
    use super::*;
    use crate::bitboard::{DIAG_RAYS, ORTHO_RAYS};

    #[test]
    fn ray_table_segments_match_inclusive_ray_mask() {
        for k in 0..64usize {
            for rays in [&DIAG_RAYS, &ORTHO_RAYS] {
                for d in 0..4 {
                    let ray = rays[d][k];
                    let mut sqs = ray;
                    while sqs != 0 {
                        let b = sqs.trailing_zeros() as usize;
                        sqs &= sqs - 1;
                        let seg = (ray & !rays[d][b]) | square_mask(k as u8);
                        assert_eq!(seg, ray_mask_inclusive(k as u8, b as u8), "k={k} b={b} d={d}");
                    }
                }
            }
        }
    }

    #[test]
    fn legal_filter_state_pins_and_checks() {
        let mut board = Board::new();
        // Rook e8 pins knight e2, bishop a5 pins pawn d2, queen h4 checks e1.
        board.set_fen("4r1k1/8/8/b7/7q/8/3PN3/4K3 w - - 0 1");
        let (count, evasion, pins) = board.legal_filter_state(Color::White);
        assert_eq!(count, 1);
        assert_eq!(evasion, ray_mask_inclusive(4, 31));
        assert_eq!(pins[12], ray_mask_inclusive(4, 60));
        assert_eq!(pins[11], ray_mask_inclusive(4, 32));
        assert_eq!(pins.iter().filter(|&&m| m != u64::MAX).count(), 2);
    }

    fn assert_same_legal_moves(board: &mut Board, ctx: &str) {
        let mut fused = Vec::new();
        let mut reference = Vec::new();
        for captures_only in [false, true] {
            let before = board.clone();
            board.generate_legal_moves(captures_only, &mut fused);
            board.generate_legal_moves_reference(captures_only, &mut reference);
            assert!(*board == before, "board changed by movegen: {ctx}");
            // Same set; pawn moves come set-wise, so the order may differ.
            let mut a: Vec<u16> = fused.iter().map(|m| m.raw()).collect();
            let mut b: Vec<u16> = reference.iter().map(|m| m.raw()).collect();
            a.sort_unstable();
            b.sort_unstable();
            assert_eq!(a, b, "captures_only={captures_only} {ctx}");
            // The same list, order included, from the enemy attack map.
            let attacks = movegen::threat_maps(board, board.side_to_move.opposite()).all;
            let mut mapped = Vec::new();
            board.generate_legal_moves_with(captures_only, Some(attacks), &mut mapped);
            assert!(mapped == fused, "attack map, captures_only={captures_only} {ctx}");
        }
    }

    fn walk(board: &mut Board, depth: u32, fen: &str) {
        assert_same_legal_moves(board, fen);
        if depth == 0 {
            return;
        }
        let mut moves = Vec::new();
        board.generate_legal_moves(false, &mut moves);
        for mv in moves {
            let undo = board.make_move(mv);
            walk(board, depth - 1, fen);
            board.undo_move(mv, undo);
        }
    }

    /// The fused legal generator must reproduce the pseudo-generate-then-
    /// filter reference element for element (move ordering ties depend on
    /// the order). Walks full trees from perft/tactical positions; set
    /// RUSTDUCK_MOVEGEN_FENS to a `FEN;result` file to also check its first
    /// 20k positions and their children.
    #[test]
    fn fused_legal_movegen_matches_reference() {
        let positions: [(&str, u32); 10] = [
            ("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1", 3),
            ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 3),
            ("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", 4),
            ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 3),
            ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", 3),
            ("r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10", 2),
            ("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", 3),
            ("8/8/8/3pP3/8/8/8/8 w - d6 0 1", 1),
            ("8/P7/8/8/8/8/7p/7k w - - 0 1", 3),
            ("8/8/8/K2pP2q/8/8/8/7k w - d6 0 1", 3),
        ];
        let mut board = Board::new();
        for (fen, depth) in positions {
            board.set_fen(fen);
            walk(&mut board, depth, fen);
        }

        if let Ok(path) = env_var("MOVEGEN_FENS") {
            let text = std::fs::read_to_string(&path).expect("read RUSTDUCK_MOVEGEN_FENS");
            let mut n = 0usize;
            for line in text.lines().take(20_000) {
                let fen = line.split(';').next().unwrap();
                board.set_fen(fen);
                walk(&mut board, 1, fen);
                n += 1;
            }
            eprintln!("fused movegen matched reference on {n} file positions");
        }
    }
}
