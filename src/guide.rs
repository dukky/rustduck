//! A guide for which moves to skip (docs/skip-guide-2027-01-01.md): what is known of a move for a few table reads.
use super::*;
use crate::bitboard as bb;

/// Facts of a node that hold for all its moves.
pub(crate) struct NodeFacts {
    occ: u64,
    own: [u64; 6],
    them: [u64; 6],
    them_occ: u64,
    /// Attacked by us, by once and by at least twice.
    once: u64,
    twice: u64,
    maps: ThreatMaps,
    king: usize,
    zone: u64,
    white: bool,
    pub(crate) hanging: u64,
}

pub(crate) const NF: usize = 12;

fn attacks(kind: usize, sq: usize, white: bool, occ: u64) -> u64 {
    match kind {
        0 => bb::pawn_attackers(!white as usize ^ 1, sq),
        1 => bb::knight_attacks(sq),
        2 => bb::bishop_attacks(sq, occ),
        3 => bb::rook_attacks(sq, occ),
        4 => bb::bishop_attacks(sq, occ) | bb::rook_attacks(sq, occ),
        _ => bb::king_attacks(sq),
    }
}

impl NodeFacts {
    pub(crate) fn new(board: &Board, maps: &ThreatMaps) -> Self {
        let us = color_index(board.side_to_move);
        let white = board.side_to_move == Color::White;
        let (own, them) = (board.bb.pieces[us], board.bb.pieces[1 - us]);
        let occ = board.bb.occ_all();
        let (mut once, mut twice) = (0u64, 0u64);
        for (k, &p) in own.iter().enumerate() {
            let mut p = p;
            while p != 0 {
                let a = attacks(k, p.trailing_zeros() as usize, white, occ);
                twice |= once & a;
                once |= a;
                p &= p - 1;
            }
        }
        let king = them[5].trailing_zeros() as usize & 63;
        let maps = if maps.all != 0 { maps.clone() } else { threat_maps(board, board.side_to_move.opposite()) };
        let lesser = ((own[1] | own[2]) & maps.pawn) | (own[3] & maps.minor) | (own[4] & maps.rook);
        let hanging = lesser | ((own[0] | own[1] | own[2] | own[3] | own[4]) & maps.all & !once);
        Self { occ, own, them, them_occ: board.bb.occ[1 - us], once, twice, maps, king, zone: bb::king_attacks(king) | 1 << king, white, hanging }
    }

    /// Small whole numbers, one for each fact.
    pub(crate) fn of(&self, board: &Board, mv: Move) -> [i16; NF] {
        let (from, to, k) = (mv.from() as usize, mv.to() as usize, mover_kind(board, mv));
        let (f, t) = (1u64 << from, 1u64 << to);
        let lesser = match k { 1 | 2 => self.maps.pawn, 3 => self.maps.minor, 4 => self.maps.rook, _ => 0 };
        let level = |s: u64, guarded: bool| if lesser & s != 0 { 3 } else if self.maps.all & s == 0 { 0 } else if guarded { 1 } else { 2 };
        let occ = self.occ & !f | t;
        let before = attacks(k, from, self.white, self.occ);
        let guarded_to = self.twice & t != 0 || (self.once & t != 0 && before & t == 0) || (k == 0 && self.once & t != 0);
        let guarded_from = self.once & f != 0;
        let now = attacks(k, to, self.white, occ);
        // The best new victim: more than the mover, or not guarded by them.
        let new = now & !before & self.them_occ & !t;
        let mut victim = 0;
        for v in (0..5).rev() {
            let hit = new & self.them[v];
            if hit != 0 && (v > k || hit & !self.maps.all != 0) && !(v == 2 && k == 1 && hit & !self.maps.all == 0) {
                victim = v as i16 + 1;
                break;
            }
        }
        let zone = ((now & self.zone).count_ones() as i16 - (before & self.zone).count_ones() as i16).clamp(-2, 3);
        let dist = |a: usize| ((a & 7) as i16 - (self.king & 7) as i16).abs().max(((a >> 3) as i16 - (self.king >> 3) as i16).abs());
        let rank = if self.white { to >> 3 } else { 7 - (to >> 3) } as i16;
        let pawn = if k != 0 {
            0
        } else {
            let file = 0x0101_0101_0101_0101u64 << (to & 7);
            let span = file | (file & !0x8080_8080_8080_8080) << 1 | (file & !0x0101_0101_0101_0101) >> 1;
            let ahead = if self.white { if to >= 56 { 0 } else { !0u64 << ((to | 7) + 1) } } else { (1u64 << (to & !7)) - 1 };
            rank + if span & ahead & self.them[0] == 0 { 8 } else { 0 }
        };
        // What this move leaves behind: our pieces that it guarded and that are attacked.
        let left = before & !now & self.maps.all & (self.own[0] | self.own[1] | self.own[2] | self.own[3] | self.own[4]) & !f;
        let left = (left & !self.twice != 0) as i16 + (left != 0) as i16;
        // Another piece hangs and stays so?
        let others = (self.hanging & !f).count_ones().min(3) as i16;
        [k as i16, level(f, guarded_from), level(t, guarded_to), victim, zone, dist(to), dist(to) - dist(from), pawn, left, others, if self.white { to } else { to ^ 56 } as i16, if self.white { from } else { from ^ 56 } as i16]
    }
}

use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
macro_rules! opts {
    ($($id:ident $uci:literal $def:literal;)*) => {
        $(pub(crate) static $id: AtomicI32 = AtomicI32::new($def);)*
        pub(crate) fn set(name: &str, v: i32) -> bool {
            $(if name == $uci.to_ascii_lowercase() { $id.store(v, Relaxed); return true; })*
            false
        }
        pub(crate) fn options() -> String {
            [$(format!("option name {} type spin default {} min -100000 max 100000\n", $uci, $def)),*].concat()
        }
    };
}
opts! {
    GUIDE "Guide" 0;            // 0 today's rules, 1 the full guide, 2 the plain formula, 3 the full guide with marks dealt out at random among moves of the same depth, kind and number
    SKIP "GuideSkip" 150;       // a move is skipped when its worth is under -this / 64
    SLOPE "GuideSlope" 0;       // ... plus this for each ply of depth
    MAXD "GuideMaxDepth" 8;
    BAND "GuideBand" 25;        // where even static value + the futility margin + this stays under alpha today's rules hold
    PART "GuidePart" 0;         // 0 the guide decides alone, 1 it only rescues what today's rules drop, 2 it only skips more, 3 it says which dropped quiets may ask for the captures (SurvKeep)
    MIND "GuideMinDepth" 1;
    CHECKS "GuideChecks" 0;     // 0: a checking move is never skipped
    VERIFY "GuideVerify" 0;     // 0: singular verification keeps today's rules (the fit never saw it)
}

/// What the marks of all moves of a node share.
pub(crate) struct NodeIn {
    pub(crate) depth: i32,
    pub(crate) kind: usize,
    pub(crate) se: i32,
    pub(crate) improving: bool,
    pub(crate) tt_pv: bool,
    pub(crate) tt: Option<(i32, i32)>,
    pub(crate) men: u32,
}
pub(crate) struct MoveIn {
    pub(crate) class: usize,
    pub(crate) pos: usize,
    pub(crate) hist: i32,
    pub(crate) cont: i32,
    pub(crate) cap: i32,
    pub(crate) see: i32,
    pub(crate) check: bool,
    pub(crate) best: i32,
}

#[rustfmt::skip]
#[path = "guide_full.rs"]
mod full;
#[rustfmt::skip]
#[path = "guide_plain.rs"]
mod plain;

/// The steps of a node's numbers, and where its rows begin in the tables.
#[derive(Default)]
pub(crate) struct NodeBins {
    depth: u8,
    margin: u8,
    margin4: u8,
    cut: u8,
    improving: u8,
    tt_pv: u8,
    tt_depth: u8,
    tt_score: u8,
    few: u8,
    hanging: u8,
    base: [u16; 32],
    fixed: i32,
}
const _: () = assert!(full::TERMS <= 32 && plain::TERMS <= 32);
#[derive(Default)]
pub(crate) struct MoveBins {
    pos: u8,
    class: u8,
    see: u8,
    hist: u8,
    cont: u8,
    cap: u8,
    check: u8,
    best: u8,
    kind: u8,
    from_state: u8,
    to_state: u8,
    victim: u8,
    zone: u8,
    left: u8,
    others: u8,
    pawn: u8,
    dist: u8,
    to: u8,
    fr: u8,
}

#[inline(always)]
fn bin<const N: usize>(x: i32, e: &[i32; N]) -> u8 {
    e.iter().map(|&a| (x >= a) as i32).sum::<i32>() as u8
}
const PLACES: [i32; 11] = [1, 2, 3, 4, 6, 8, 10, 13, 17, 22, 30];
const HIST: [i32; 13] = [-8000, -4000, -2000, -1000, -400, -100, 0, 1, 300, 1000, 2500, 5000, 9000];

impl NodeBins {
    pub(crate) fn new(n: &NodeIn, hanging: u64, plain: bool) -> Self {
        let (ttd, tts) = n.tt.unwrap_or((-1, 0));
        let known = ttd >= 0;
        let mut b = Self {
            depth: bin(n.depth, &[1, 2, 3, 4, 5, 6, 8, 11]),
            margin: bin(n.se, &[-700, -400, -250, -160, -100, -60, -30, 0, 30, 70, 130, 250]),
            margin4: bin(n.se, &[-250, -60, 30]),
            cut: n.kind as u8,
            improving: n.improving as u8,
            tt_pv: n.tt_pv as u8,
            tt_depth: if known { bin(ttd - n.depth, &[-90, -3, 0]) } else { 0 },
            tt_score: bin(if known { tts } else { 0 }, &[-150, -60, -20, 0, 20, 60, 150]),
            few: (n.men < 16) as u8,
            hanging: hanging.count_ones().min(2) as u8,
            ..Self::default()
        };
        if plain {
            plain::prepare(&mut b)
        } else {
            full::prepare(&mut b)
        }
        b
    }

    /// Log odds that the move matters, plus the log of what it protects over what it costs, 1/64 nat.
    #[inline(always)]
    pub(crate) fn mark(&self, m: &MoveIn, f: &[i16; NF], plain: bool) -> i32 {
        let b = MoveBins {
            pos: bin(m.pos as i32, &PLACES),
            class: m.class as u8 - 1,
            see: bin(m.see, &[-800, -450, -300, -200, -90, -1, 0, 1, 100, 300]),
            hist: bin(m.hist, &HIST),
            cont: bin(m.cont, &HIST),
            cap: bin(m.cap, &[-8000, -3000, -800, 0, 1, 800, 3000, 8000]),
            check: m.check as u8,
            best: bin(m.best, &[-600, -350, -200, -120, -60, -25, -8]),
            kind: f[0] as u8,
            from_state: f[1] as u8,
            to_state: f[2] as u8,
            victim: f[3] as u8,
            zone: (f[4] + 2) as u8,
            dist: f[5] as u8,
            pawn: f[7] as u8,
            left: f[8] as u8,
            others: f[9] as u8,
            to: f[10] as u8,
            fr: f[11] as u8,
        };
        if plain {
            plain::sum(self, &b) + plain::worth(self, &b)
        } else {
            full::sum(self, &b) + full::worth(self, &b)
        }
    }
}

/// For the control: marks dealt out at random among the moves of one depth, kind and place in the list.
#[derive(Default)]
pub(crate) struct Deal {
    ring: Vec<Vec<i32>>,
    rng: u64,
}
impl Deal {
    pub(crate) fn swap(&mut self, depth: i32, class: usize, pos: usize, z: i32) -> i32 {
        self.rng = (self.rng ^ 0x9E37_79B9_7F4A_7C15).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        self.rng ^= self.rng >> 29;
        self.ring.resize(16 * 6 * 12, Vec::new());
        let p = bin(pos as i32, &PLACES) as usize;
        let r = &mut self.ring[(depth.clamp(0, 15) as usize * 6 + class) * 12 + p];
        if r.len() < 256 {
            r.push(z);
            return r[self.rng as usize % r.len()];
        }
        std::mem::replace(&mut r[self.rng as usize % 256], z)
    }
}
