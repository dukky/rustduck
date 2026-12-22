//! Research only (branch research/late-switch, never merged): one-event interventions in
//! the search, per-class policies and a watch on one path. Single-threaded diagnostics.
#![allow(static_mut_refs)]
use super::*;

pub(crate) const LMR_LESS: usize = 0; // reduced move: one ply less reduction
pub(crate) const LMR_MORE: usize = 1; // one ply more
pub(crate) const VERIFY: usize = 2; // reduced fail-low: search again at full depth
pub(crate) const IIR: usize = 3; // skip the no-TT-move reduction
pub(crate) const RFP: usize = 4; // ignore a static-eval cutoff
pub(crate) const RAZOR: usize = 5;
pub(crate) const NMP: usize = 6; // ignore a null-move cutoff
pub(crate) const PROBCUT: usize = 7;
pub(crate) const QPRUNE: usize = 8; // node's first quiet prune: prune no quiets at this node
pub(crate) const CAPSEE: usize = 9; // node's first losing-capture prune: likewise
pub(crate) const TTCUT: usize = 10; // ignore a table cutoff
pub(crate) const MULTICUT: usize = 11;
pub(crate) const SE_EXT: usize = 12; // drop a singular extension
pub(crate) const SE_NEG: usize = 13; // drop a negative extension
pub(crate) const ORDER: usize = 14; // second-best quiet before the best at the first quiet pick
pub(crate) const EDGE_UP: usize = 15; // control: any searched move, one ply deeper
pub(crate) const EDGE_DN: usize = 16; // control: any searched move, one ply shallower
pub(crate) const KILLERS: usize = 17; // control: forget the killers at one node
pub(crate) const N: usize = 18;

pub(crate) struct Probe {
    pub on: bool,
    pub prefix: u64,
    pub counts: [[u32; 3]; N],
    pub tgt: Option<(usize, usize, u32)>,
    pub fired: Option<(u64, usize, i32, u16)>,
    pub pol_mask: u32,
    pub pol_p: u32,
    pub salt: u64,
    pub tick: u64,
    pub path: [u16; MAX_PLY + 1],
    pub watch: Vec<u16>,
    pub want: u16,
    pub root_depth: i32,
    pub log: String,
    /// Force the wanted move at the watched node: 1 = never reduce/prune it, 2 = also try it first.
    pub force: u8,
    /// Stage 2: count and fire by node window (0-100k, 100-200k, 200-500k) instead of depth group.
    pub win: bool,
    /// Fire a control at the first hit of (class, depth) at or after this node count.
    pub near: Option<(usize, i32, u64)>,
    pub iters: Vec<(i32, u16, i32, u64)>,
}
pub(crate) static mut P: Probe = Probe {
    on: false, prefix: u64::MAX, counts: [[0; 3]; N], tgt: None, fired: None, pol_mask: 0, pol_p: 0, salt: 0, tick: 0,
    path: [0; MAX_PLY + 1], watch: Vec::new(), want: 0, root_depth: 0, log: String::new(), force: 0, win: false, near: None, iters: Vec::new(),
};

pub(crate) fn id(m: Move) -> u16 {
    m.from() as u16 | (m.to() as u16) << 6
}
#[inline(always)]
pub(crate) fn p() -> &'static mut Probe {
    unsafe { &mut *std::ptr::addr_of_mut!(P) }
}
pub(crate) fn bucket(depth: i32) -> usize {
    if depth <= 6 { 0 } else if depth <= 8 { 1 } else { 2 }
}
#[inline(always)]
pub(crate) fn hit(class: usize, depth: i32, ply: usize, nodes: u64) -> bool {
    let q = p();
    if !q.on || nodes > q.prefix {
        return false;
    }
    if let Some((c, d, at)) = q.near {
        if c == class && d == depth && nodes >= at {
            q.near = None;
            q.fired = Some((nodes, ply, depth, q.path[1]));
            return true;
        }
        return false;
    }
    let b = if q.win && q.pol_mask == 0 {
        let w = if nodes < 100_000 { 0 } else if nodes < 200_000 { 1 } else { 2 };
        if depth < 7 + w as i32 {
            return false;
        }
        w
    } else {
        bucket(depth)
    };
    let n = q.counts[class][b];
    q.counts[class][b] = n + 1;
    if q.pol_mask != 0 {
        if q.pol_mask >> class & 1 == 0 {
            return false;
        }
        q.tick += 1;
        let mut h = q.salt ^ q.tick.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h = (h ^ (h >> 31)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        h ^= h >> 29;
        return (h & 1023) < q.pol_p as u64;
    }
    if q.tgt == Some((class, b, n)) {
        q.fired = Some((nodes, ply, depth, q.path[1]));
        return true;
    }
    false
}
#[inline(always)]
pub(crate) fn step(ply: usize, m: Option<Move>) {
    p().path[ply] = m.map_or(0, id);
}
/// This node is the end of the watched path.
#[inline(always)]
pub(crate) fn watched(ply: usize) -> bool {
    let q = p();
    q.on && q.want != 0 && q.watch.len() == ply && q.path[1..=ply] == q.watch[..]
}
#[macro_export]
macro_rules! plog {
    ($($t:tt)*) => {{ use std::fmt::Write; let _ = write!($crate::probe::p().log, $($t)*); }};
}

fn mv_id(s: &str) -> u16 {
    let b = s.as_bytes();
    let sq = |f: u8, r: u8| (f - b'a') as u16 + 8 * (r - b'1') as u16;
    sq(b[0], b[1]) | sq(b[2], b[3]) << 6
}
pub(crate) fn name(m: u16) -> String {
    let sq = |s: u16| format!("{}{}", (b'a' + (s % 8) as u8) as char, (b'1' + (s / 8) as u8) as char);
    if m == 0 { "0000".into() } else { sq(m & 63) + &sq(m >> 6) }
}

/// `probe <file> <hash MB>`: one task per line,
/// id|fen|moves|nodes|prefix|mode|args  with mode one of
///   base | ev class bucket ordinal | pol mask p salt | noise salt | only move | watch path want force
pub(crate) fn handle(cmd: &str, board: &mut Board, engine: &mut EngineState) {
    let t: Vec<&str> = cmd.split_whitespace().collect();
    engine.own_book = false;
    engine.set_threads(1);
    engine.set_hash(t[2].parse().unwrap());
    search::QUIET_SEARCH.with(|q| q.set(true));
    for line in std::fs::read_to_string(t[1]).unwrap().lines() {
        let f: Vec<&str> = line.split('|').collect();
        engine.clear_for_new_game();
        let mv = if f[2].is_empty() { String::new() } else { format!(" moves {}", f[2]) };
        handle_position(&format!("position fen {}{}", f[1], mv), board, engine);
        let a: Vec<&str> = f[5].split_whitespace().collect();
        let q = p();
        q.on = true;
        q.prefix = f[4].parse().unwrap();
        q.counts = [[0; 3]; N];
        q.tgt = None; q.fired = None; q.pol_mask = 0; q.tick = 0; q.path = [0; MAX_PLY + 1];
        q.watch.clear(); q.want = 0; q.log.clear(); q.iters.clear(); q.force = 0; q.win = false; q.near = None;
        let mut go = format!("go nodes {}", f[3]);
        let n = |i: usize| a[i].parse::<u64>().unwrap();
        match a[0] {
            "wbase" => q.win = true,
            "wev" => { q.win = true; q.tgt = Some((n(1) as usize, n(2) as usize, n(3) as u32)); }
            "near" => q.near = Some((n(1) as usize, n(2) as i32, n(3))),
            "ev" => q.tgt = Some((n(1) as usize, n(2) as usize, n(3) as u32)),
            "pol" => { q.pol_mask = n(1) as u32; q.pol_p = n(2) as u32; q.salt = n(3); }
            "noise" => {
                let mut s = n(1).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
                for h in engine.history.iter_mut().flatten().flatten().flatten().flatten() {
                    s ^= s << 13; s ^= s >> 7; s ^= s << 17;
                    *h = (s % 17) as i16 - 8;
                }
            }
            "only" => go += &format!(" searchmoves {}", a[1]),
            "watch" => {
                q.watch = a[1].split(',').map(mv_id).collect();
                q.want = mv_id(a[2]);
                q.force = n(3) as u8;
            }
            _ => {}
        }
        search::handle_go(&go, board, engine);
        let it: Vec<String> = q.iters.iter().map(|(d, m, s, n)| format!("{d},{},{s},{n}", name(*m))).collect();
        let c = if a[0] == "base" || a[0] == "wbase" { q.counts.iter().map(|x| format!("{},{},{}", x[0], x[1], x[2])).collect::<Vec<_>>().join(" ") } else { String::new() };
        let fi = q.fired.map_or(String::new(), |(n, pl, d, m)| format!("{n},{pl},{d},{}", name(m)));
        println!("{}|{}|{}|{}|{}", f[0], it.join(" "), c, fi, q.log);
        flush_stdout();
        q.on = false;
    }
}
