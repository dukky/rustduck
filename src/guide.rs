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

pub(crate) const NF: usize = 14;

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

    /// Small whole numbers, one for each fact. `reply` = the move that beat the last move searched here.
    pub(crate) fn of(&self, board: &Board, mv: Move, reply: Option<Move>) -> [i16; NF] {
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
        let (mut answers, mut kind) = (0, 0);
        if let Some(r) = reply {
            let (a, b) = (r.from() as usize, r.to() as usize);
            let took = self.own.iter().any(|p| p & (1 << b) != 0);
            kind = 1 + took as i16;
            answers = if to == a {
                5
            } else if from == b {
                4
            } else if bb::BETWEEN[a][b] & t != 0 {
                3
            } else if now & (1 << b) != 0 && before & (1 << b) == 0 {
                2
            } else if before & (1 << b) != 0 && now & (1 << b) == 0 {
                -1
            } else {
                0
            };
            if bb::BETWEEN[a][b] & f != 0 && answers == 0 {
                answers = 1;
            }
        }
        [k as i16, level(f, guarded_from), level(t, guarded_to), victim, zone, dist(to), dist(to) - dist(from), pawn, left, others, answers, kind, if self.white { to } else { to ^ 56 } as i16, if self.white { from } else { from ^ 56 } as i16]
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
    GUIDE "Guide" 0;            // 0 today's rules, 1 the full guide, 2 the plain formula, 3 the full guide with marks dealt out at random
    SKIP "GuideSkip" 150;       // a move is skipped when its worth is under -this / 64
    SLOPE "GuideSlope" 0;       // ... plus this for each ply of depth
    MAXD "GuideMaxDepth" 8;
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

pub(crate) struct Tables {
    bias: i32,
    terms: Vec<(Vec<u8>, Vec<i16>)>,
    worth: Vec<i16>,
}

const SIZES: [(&str, usize); 31] = [
    ("d", 9), ("p", 12), ("c", 5), ("s", 13), ("e", 11), ("h", 14), ("q", 14), ("k", 6), ("K", 2), ("f", 4), ("t", 4), ("v", 6), ("z", 6), ("a", 7), ("x", 3), ("l", 3),
    ("o", 4), ("w", 16), ("i", 2), ("y", 2), ("g", 2), ("T", 4), ("S", 8), ("D", 8), ("B", 8), ("m", 2), ("to", 64), ("fr", 64), ("u", 9), ("n", 3), ("E", 4),
];

fn bin(x: i32, e: &[i32]) -> u8 {
    e.iter().filter(|&&a| x >= a).count() as u8
}

impl Tables {
    fn parse(text: &str) -> Self {
        let mut t = Tables { bias: 0, terms: Vec::new(), worth: Vec::new() };
        for line in text.lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            if w.len() == 1 {
                t.bias = w[0].parse().unwrap();
                continue;
            }
            let v: Vec<i16> = w[1..].iter().map(|x| x.parse().unwrap()).collect();
            if w[0] == "worth" {
                t.worth = v;
                continue;
            }
            let id: Vec<u8> = w[0].split_terminator(',').map(|n| SIZES.iter().position(|s| s.0 == n).unwrap() as u8).collect();
            assert_eq!(v.len(), id.iter().map(|&i| SIZES[i as usize].1).product::<usize>());
            t.terms.push((id, v));
        }
        t
    }

    pub(crate) fn full() -> &'static Self {
        static T: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
        T.get_or_init(|| Self::parse(include_str!("guide_full.txt")))
    }
    pub(crate) fn plain() -> &'static Self {
        static T: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
        T.get_or_init(|| Self::parse(include_str!("guide_plain.txt")))
    }

    /// (log odds that the move matters, the same plus the log of what it protects over what it costs), 1/64 nat.
    pub(crate) fn mark(&self, n: &NodeIn, m: &MoveIn, f: &[i16; NF], hanging: u64) -> (i32, i32) {
        let d = bin(n.depth, &[1, 2, 3, 4, 5, 6, 8, 11]);
        let p = bin(m.pos as i32, &[1, 2, 3, 4, 6, 8, 10, 13, 17, 22, 30]);
        const H: [i32; 13] = [-8000, -4000, -2000, -1000, -400, -100, 0, 1, 300, 1000, 2500, 5000, 9000];
        let c = m.class as u8 - 1;
        let (ttd, tts) = n.tt.unwrap_or((-1, 0));
        let b: [u8; 31] = [
            d, p, c,
            bin(n.se, &[-700, -400, -250, -160, -100, -60, -30, 0, 30, 70, 130, 250]),
            bin(m.see, &[-800, -450, -300, -200, -90, -1, 0, 1, 100, 300]),
            bin(m.hist, &H), bin(m.cont, &H),
            f[0] as u8, n.kind as u8, f[1] as u8, f[2] as u8, f[3] as u8, (f[4] + 2) as u8, (f[10] + 1) as u8, f[11] as u8, f[8] as u8, f[9] as u8, f[7] as u8,
            n.improving as u8, n.tt_pv as u8, m.check as u8,
            if ttd >= 0 { bin(ttd - n.depth, &[-90, -3, 0]) } else { 0 },
            bin(if ttd >= 0 { tts } else { 0 }, &[-150, -60, -20, 0, 20, 60, 150]),
            f[5] as u8,
            bin(m.best, &[-600, -350, -200, -120, -60, -25, -8]),
            (n.men < 16) as u8, f[12] as u8, f[13] as u8,
            bin(m.cap, &[-8000, -3000, -800, 0, 1, 800, 3000, 8000]),
            hanging.count_ones().min(2) as u8,
            bin(n.se, &[-250, -60, 30]),
        ];
        let mut z = self.bias;
        for (id, v) in &self.terms {
            let mut i = 0;
            for &k in id {
                i = i * SIZES[k as usize].1 + b[k as usize] as usize;
            }
            z += v[i] as i32;
        }
        (z, z + self.worth[((d as usize * 12 + p as usize) * 5 + c as usize) * 4 + b[30] as usize] as i32)
    }
}

/// For the control: marks dealt out at random among the moves of one depth.
#[derive(Default)]
pub(crate) struct Deal {
    ring: Vec<Vec<i32>>,
    rng: u64,
}
impl Deal {
    pub(crate) fn swap(&mut self, depth: i32, z: i32) -> i32 {
        self.rng = (self.rng ^ 0x9E37_79B9_7F4A_7C15).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        self.rng ^= self.rng >> 29;
        self.ring.resize(16, Vec::new());
        let r = &mut self.ring[depth.clamp(0, 15) as usize];
        if r.len() < 1024 {
            r.push(z);
            return r[self.rng as usize % r.len()];
        }
        std::mem::replace(&mut r[self.rng as usize % 1024], z)
    }
}
