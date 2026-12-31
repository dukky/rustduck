//! Research only (bet-replies-1231): remembered replies, scripted searches, threat zones, counters.
//! One search thread; the state is a plain static.
#![allow(static_mut_refs)]
use crate::*;
use std::io::Write;

pub(crate) const RULES: usize = 14;
pub(crate) const RULE_NAMES: [&str; RULES] = [
    "all", "null", "z1", "zl", "zt", "zl_quiet", "threat", "threat_zl", "threat_zt_quiet", "coin", "rank4", "rank8", "planted", "threat_z1",
];
const DEFAULT: u16 = 0x7fff;
const TBL: usize = 1 << 21;

#[derive(Clone, Copy, Default)]
struct Ent { key: u64, mv: [u16; 3] }

pub(crate) struct Rp {
    pub(crate) var: u8, // 0 off, 1 known, 2 first, 3 seq, 4 seq+known, 5 wrong, 6 self, 9 zones
    pub(crate) mode: u8, // 0 real, 1 scripted, 2 free null move
    pub(crate) path: [u16; 256],
    pub(crate) id: [u32; 256],
    pub(crate) next: u32,
    ring: Vec<[u32; 64]>,
    ringn: [u8; 256],
    pub(crate) base: usize,
    pub(crate) sid: u32,
    tbl: Vec<Ent>,
    pub(crate) inside: u32,
    // counters by bucket of child depth
    pub(crate) tries: [u64; 5], pub(crate) succ: [u64; 5], pub(crate) fals: [u64; 5],
    pub(crate) cov: [u64; 5], pub(crate) refn: [u64; 5], pub(crate) refc: [u64; 5],
    pub(crate) cost: u64,
    // zones
    pub(crate) r1: u64, pub(crate) rl: u64, pub(crate) rt: u64,
    pub(crate) zcov: [u64; RULES], pub(crate) zn: [u64; RULES], pub(crate) zgood: [u64; RULES], pub(crate) zcut: [u64; RULES],
    pub(crate) rng: u64,
    /// Squares of the move that last cut at each ply.
    pub(crate) cut: [u64; 256],
    pub(crate) share: [[[u32; 2]; 32]; 5],
    pub(crate) rows: Vec<String>,
    pub(crate) log: Vec<String>,
    pub(crate) pos: String,
    pub(crate) iter: i32,
}

static mut RP: Option<Box<Rp>> = None;
static mut ON: bool = false;

#[inline(always)]
pub(crate) fn on() -> bool { unsafe { ON } }
#[inline(always)]
pub(crate) fn rp() -> &'static mut Rp { unsafe { RP.as_mut().unwrap() } }
#[inline(always)]
pub(crate) fn mode() -> u8 { if on() { rp().mode } else { 0 } }

pub(crate) fn bucket(d: i32) -> usize { match d { ..=1 => 0, 2 => 1, 3..=4 => 2, 5..=7 => 3, _ => 4 } }

fn mix(h: u64, v: u64) -> u64 { let x = (h ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15); x ^ (x >> 29) }

impl Rp {
    fn reset(&mut self) {
        let var = self.var;
        let (tbl, rows) = (std::mem::take(&mut self.tbl), std::mem::take(&mut self.rows));
        *self = Rp::fresh(var);
        self.tbl = tbl;
        self.tbl.fill(Ent::default());
        self.rows = rows;
    }
    fn fresh(var: u8) -> Self {
        Rp { var, mode: 0, path: [0; 256], id: [0; 256], next: 0, ring: vec![[0; 64]; 256], ringn: [0; 256], base: 0, sid: 0, tbl: Vec::new(),
            inside: 0, tries: [0; 5], succ: [0; 5], fals: [0; 5], cov: [0; 5], refn: [0; 5], refc: [0; 5], cost: 0,
            r1: 0, rl: 0, rt: 0, zcov: [0; RULES], zn: [0; RULES], zgood: [0; RULES], zcut: [0; RULES],
            rng: 0x1231, cut: [0; 256], share: [[[0; 2]; 32]; 5], rows: Vec::new(), log: Vec::new(), pos: String::new(), iter: 0 }
    }
    pub(crate) fn coin(&mut self, pct: u64) -> bool { crate::tt::splitmix64(&mut self.rng) % 100 < pct }
    /// A name for the node at `ply`.
    pub(crate) fn new_id(&mut self, ply: usize) -> u32 {
        self.next += 1;
        let n = self.ringn[ply] as usize;
        self.ring[ply][n % 64] = self.next;
        self.ringn[ply] = (n as u8).wrapping_add(1);
        self.next
    }
    /// The node searched at this ply some 60 nodes ago.
    pub(crate) fn wrong_id(&self, ply: usize) -> u32 { self.ring[ply][(self.ringn[ply] as usize + 3) % 64] }
    fn put(&mut self, key: u64, mv: u16) {
        let e = &mut self.tbl[key as usize & (TBL - 1)];
        if e.key != key { *e = Ent { key, mv: [mv, 0, 0] }; return; }
        if e.mv[0] == mv { return; }
        if e.mv[1] == mv { e.mv.swap(0, 1); return; }
        e.mv = [mv, e.mv[0], e.mv[1]];
    }
    fn get(&self, key: u64) -> [u16; 3] {
        let e = &self.tbl[key as usize & (TBL - 1)];
        if e.key == key { e.mv } else { [0; 3] }
    }
    /// The side to move at `ply` cut with `mv`: remember it under every node
    /// above whose mover is the other side.
    pub(crate) fn record(&mut self, ply: usize, mv: u16) {
        if self.var >= 9 { return; }
        let mut p = ply as i32 - 1;
        while p >= 0 {
            let id = self.id[p as usize];
            if id != 0 {
                let (exact, def) = self.keys(id, p as usize, ply);
                self.put(exact, mv);
                if let Some(d) = def { self.put(d, mv); }
            }
            p -= 2;
        }
    }
    /// Key of the line from the child of the node at `p` to `ply`, and the same with the last defence left open.
    fn keys(&self, id: u32, p: usize, ply: usize) -> (u64, Option<u64>) {
        let mut h = mix(0x51_7cc1, id as u64);
        let mut def = None;
        for q in p + 1..ply {
            if q + 1 == ply { def = Some(mix(h, DEFAULT as u64 + 1)); }
            h = mix(h, self.path[q] as u64 + 1);
        }
        (h, def)
    }
    /// What the scripted opponent may play at `ply`.
    pub(crate) fn script(&self, ply: usize, known: [Option<Move>; 4]) -> [u16; 10] {
        let mut out = [0u16; 10];
        let seq = matches!(self.var, 3 | 4 | 5 | 6) || self.var == 2 && ply == self.base + 1;
        if seq {
            let (e, d) = self.keys(self.sid, self.base, ply);
            out[..3].copy_from_slice(&self.get(e));
            if let Some(d) = d { out[3..6].copy_from_slice(&self.get(d)); }
        }
        if matches!(self.var, 1 | 4) || self.var == 2 && ply != self.base + 1 {
            for (o, k) in out[6..].iter_mut().zip(known) { *o = k.map_or(0, |m| m.raw()); }
        }
        out
    }
}

/// Squares from, between and to.
pub(crate) fn squares(mv: Move) -> u64 {
    let (f, t) = (mv.from() as usize, mv.to() as usize);
    let (bf, bt) = (1u64 << f, 1u64 << t);
    let mut z = bf | bt;
    if crate::bitboard::rook_attacks(f, 0) & bt != 0 { z |= crate::bitboard::rook_attacks(f, bt) & crate::bitboard::rook_attacks(t, bf); }
    if crate::bitboard::bishop_attacks(f, 0) & bt != 0 { z |= crate::bitboard::bishop_attacks(f, bt) & crate::bitboard::bishop_attacks(t, bf); }
    z
}

fn attacks(kind: PieceType, white: bool, sq: usize, occ: u64) -> u64 {
    use crate::bitboard::*;
    match kind {
        PieceType::Knight => knight_attacks(sq),
        PieceType::Bishop => bishop_attacks(sq, occ),
        PieceType::Rook => rook_attacks(sq, occ),
        PieceType::Queen => bishop_attacks(sq, occ) | rook_attacks(sq, occ),
        PieceType::King => king_attacks(sq),
        // a pawn of the other colour on `sq` is attacked from where ours would attack
        PieceType::Pawn => pawn_attackers(if white { 1 } else { 0 }, sq),
    }
}

/// (squares the move touches or attacks newly, whether it newly attacks a dearer or unguarded piece)
pub(crate) fn reach(board: &Board, mv: Move) -> (u64, bool) {
    let Some(p) = board.squares[mv.from() as usize] else { return (!0, true) };
    let us = color_index(p.color);
    let white = us == 0;
    let (f, t) = (mv.from() as usize, mv.to() as usize);
    let occ = board.bb.occ_all();
    let after = occ & !(1 << f) | 1 << t;
    let new = attacks(p.kind, white, t, after) & !attacks(p.kind, white, f, occ);
    let mut opened = 0u64;
    let own = &board.bb.pieces[us];
    for (k, kind) in [(2, PieceType::Bishop), (3, PieceType::Rook), (4, PieceType::Queen)] {
        let mut s = own[k] & !(1u64 << f);
        while s != 0 {
            let q = s.trailing_zeros() as usize;
            s &= s - 1;
            opened |= attacks(kind, white, q, after) & !attacks(kind, white, q, occ);
        }
    }
    let them = &board.bb.pieces[1 - us];
    let guarded = crate::movegen::threat_maps(board, if white { Color::Black } else { Color::White }).all;
    let mut dear = 0u64;
    for k in 1..5 { if k > crate::bitboard::kind_index(p.kind) || p.kind == PieceType::King { dear |= them[k]; } }
    let all_them = them[0] | them[1] | them[2] | them[3] | them[4];
    let forcing = new & (dear | all_them & !guarded) != 0 || opened & (them[3] | them[4] | all_them & !guarded) != 0;
    (1 << f | 1 << t | new | opened, forcing)
}

pub(crate) fn iteration(depth: i32, nodes: u64) {
    if !on() || rp().var > 10 && rp().pos.is_empty() { return; }
    let r = rp();
    r.iter = depth + 1;
    let j = |a: &[u64]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
    r.log.push(format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", r.pos, r.var, depth, nodes, r.cost,
        j(&r.tries), j(&r.succ), j(&r.fals), j(&r.cov), j(&r.refn), j(&r.refc), j(&r.zcov), j(&r.zn), j(&r.zgood), j(&r.zcut)));
}

/// rpbench <file> <depth> <soft nodes> <variant> <out prefix>: one line per position and iteration.
pub(crate) fn bench(cmd: &str, board: &mut Board, engine: &mut EngineState) {
    let a: Vec<&str> = cmd.split_whitespace().collect();
    let (file, depth, soft, var, out) = (a[1], a[2], a[3].parse::<u64>().unwrap(), a[4].parse::<u8>().unwrap(), a[5]);
    let mut f = std::io::BufWriter::new(std::fs::File::create(out).unwrap());
    let mut g = (var == 9).then(|| std::io::BufWriter::new(std::fs::File::create(format!("{out}.rows")).unwrap()));
    engine.own_book = false;
    engine.threads = 1;
    engine.set_hash(64);
    unsafe {
        let mut r = Box::new(Rp::fresh(var));
        r.tbl = vec![Ent::default(); TBL];
        RP = Some(r);
        ON = true;
    }
    crate::search::SOFT_NODE_LIMIT.with(|s| s.set(soft));
    crate::search::QUIET_SEARCH.with(|s| s.set(true));
    for line in std::fs::read_to_string(file).unwrap().lines() {
        let (id, pos) = line.split_once(' ').unwrap();
        engine.clear_for_new_game();
        handle_position(pos, board, engine);
        rp().reset();
        rp().pos = id.to_string();
        rp().iter = 1;
        handle_go(&format!("go depth {depth}"), board, engine);
        for l in &rp().log { writeln!(f, "{l}").unwrap(); }
        if let Some(g) = &mut g { for l in &rp().rows { writeln!(g, "{l}").unwrap(); } }
        rp().rows.clear();
        f.flush().unwrap();
    }
    unsafe { ON = false; }
}

/// UCI option ZoneArm: 0 is the engine as it is.
pub(crate) fn set_arm(v: u8) {
    unsafe {
        let mut r = Box::new(Rp::fresh(v));
        r.tbl = vec![Ent::default(); 1];
        RP = Some(r);
        ON = v != 0;
    }
}
