//! Research only (feature `disc`, branch discoveries-0101, never merged): which evaluation supplied a search value, and what
//! happens to the choice at the root when just those evaluations are moved. See docs/discoveries-study-2027-01-01.md.
//! Without the feature every hook here is an empty inline function.
#![allow(dead_code, clippy::too_many_arguments)]
use crate::tt::{Bound, TTEntry};
#[cfg(feature = "disc")]
use crate::EngineState;
use crate::{Board, Move};

#[cfg(not(feature = "disc"))]
mod off {
    use super::*;
    pub(crate) type Ret = ();
    #[inline(always)] pub(crate) fn get() -> Ret {}
    #[inline(always)] pub(crate) fn set(_: Ret) {}
    #[inline(always)] pub(crate) fn other() -> Ret {}
    #[inline(always)] pub(crate) fn draw() -> Ret {}
    #[inline(always)] pub(crate) fn futile(_: u64) -> Ret {}
    #[inline(always)] pub(crate) fn child(_: Option<Move>) -> Ret {}
    #[inline(always)] pub(crate) fn source(_: u64, _: Option<i32>, _: Option<i32>, _: Option<TTEntry>) -> Ret {}
    #[inline(always)] pub(crate) fn from_tt(_: u64, _: TTEntry) -> Ret {}
    #[inline(always)] pub(crate) fn stored(_: u64, _: i32, _: Bound, _: Ret) {}
    #[inline(always)] pub(crate) fn visit(_: &Board, _: u64, _: usize) {}
    #[inline(always)] pub(crate) fn root(_: Move, _: i32) {}
    #[inline(always)] pub(crate) fn iteration(_: i32, _: i32, _: Option<Move>, _: u64) {}
    #[inline(always)] pub(crate) fn push(_: Move) -> i32 { 0 }
    #[inline(always)] pub(crate) fn shift(_: &Board, _: u64) -> i32 { 0 }
}
#[cfg(not(feature = "disc"))]
pub(crate) use off::*;

#[cfg(feature = "disc")]
pub(crate) use on::*;

#[cfg(feature = "disc")]
mod on {
    use super::*;
    use crate::search::{handle_go, LAST_SEARCH_SCORE, QUIET_SEARCH};
    use crate::uci::handle_position;
    use crate::{move_to_uci, parse_uci_move, Color, Piece};
    use std::cell::UnsafeCell;
    use std::collections::HashMap;
    use std::io::{BufRead, Write};

    /// Where a value comes from, seen from the node that returns it.
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub(crate) struct Ret { pub kind: u8, pub key: u64, pub val: i32, pub node: u32, pub len: u32 }
    pub const OTHER: u8 = 0;
    pub const EVAL: u8 = 1;
    pub const DRAW: u8 = 2;
    pub const FUTILE: u8 = 3;
    const NIL: u32 = u32::MAX;
    const fn ret(kind: u8, key: u64, val: i32) -> Ret { Ret { kind, key, val, node: NIL, len: 0 } }

    pub const PHI: usize = 34;
    #[derive(Clone, Copy)]
    pub struct Phi { pub b: usize, pub f: [f32; PHI] }

    /// One change of the evaluation. Amounts are for the root's side to move, in search units.
    #[derive(Clone)]
    pub enum Shift {
        /// Single boards by key; amount already for the side to move there.
        Keys(Vec<(u64, i32)>),
        /// Change of the last layer per output bucket, bounded.
        Head(Vec<Phi>, f32),
        /// Around given boards, fading with the number of squares that differ.
        Near(Vec<([Option<Piece>; 64], i32)>, Color, i32),
    }

    pub struct Seen { pub key: u64, pub fen: String }
    #[derive(Default)]
    pub struct Cell { n: u64, v: Vec<Seen> }
    #[derive(Clone)]
    pub struct Iter { pub d: i32, pub score: i32, pub mv: Move, pub nodes: u64, pub moves: Vec<(Move, i32, Ret)> }

    struct T {
        on: bool,
        collect: bool,
        cur: Ret,
        arena: Vec<(Option<Move>, u32)>,
        table: HashMap<u64, [(i32, u8, Ret); 4]>,
        root: Vec<(Move, i32, Ret)>,
        iters: Vec<Iter>,
        shifts: Vec<Shift>,
        push: Vec<(Move, i32)>,
        phi: Phi,
        seen: Vec<[Cell; 2]>,
        rng: u64,
        /// Collect only under this root move, and keep the last finished iteration's.
        target: Option<Move>,
        under: Option<Move>,
        last: Vec<[Cell; 2]>,
        watch: Vec<(u64, String)>,
    }
    struct Tc(UnsafeCell<Option<Box<T>>>);
    thread_local! { static TL: Tc = const { Tc(UnsafeCell::new(None)) }; }

    fn fresh() -> Vec<[Cell; 2]> { (0..64).map(|_| Default::default()).collect() }
    #[inline(always)]
    fn t() -> Option<&'static mut T> {
        // SAFETY: one thread, no reference is held across another call into this module.
        TL.with(|c| unsafe { (*c.0.get()).as_mut().map(|b| &mut *(b.as_mut() as *mut T)) })
    }
    fn init() {
        TL.with(|c| unsafe {
            *c.0.get() = Some(Box::new(T {
                on: false, collect: false, cur: ret(OTHER, 0, 0), arena: Vec::new(), table: HashMap::new(), root: Vec::new(), iters: Vec::new(),
                shifts: Vec::new(), push: Vec::new(), phi: Phi { b: 0, f: [0.0; PHI] }, seen: fresh(), rng: 1, target: None, under: None, last: Vec::new(), watch: Vec::new(),
            }))
        });
    }

    #[inline(always)] pub(crate) fn get() -> Ret { t().map_or(ret(OTHER, 0, 0), |t| t.cur) }
    #[inline(always)] pub(crate) fn set(r: Ret) { if let Some(t) = t() { t.cur = r } }
    #[inline(always)] pub(crate) fn other() -> Ret { ret(OTHER, 0, 0) }
    #[inline(always)] pub(crate) fn draw() -> Ret { ret(DRAW, 0, 0) }
    #[inline(always)] pub(crate) fn futile(key: u64) -> Ret { ret(FUTILE, key, 0) }
    /// The current value as the parent sees it, after `mv` (None: passing).
    pub(crate) fn child(mv: Option<Move>) -> Ret {
        let Some(t) = t().filter(|t| t.on) else { return ret(OTHER, 0, 0) };
        let mut r = t.cur;
        t.arena.push((mv, r.node));
        r.node = t.arena.len() as u32 - 1;
        r.len += 1;
        r
    }
    /// Source of a static value: the evaluation itself, or the stored score that tightened it.
    pub(crate) fn source(key: u64, corr: Option<i32>, stat: Option<i32>, e: Option<TTEntry>) -> Ret {
        match (corr, stat, e) {
            (Some(c), Some(s), Some(e)) if c != s => from_tt(key, e),
            (Some(c), ..) => ret(EVAL, key, c),
            _ => other(),
        }
    }
    pub(crate) fn from_tt(key: u64, e: TTEntry) -> Ret {
        let Some(t) = t().filter(|t| t.on) else { return other() };
        t.table.get(&key).and_then(|v| v.iter().find(|x| x.0 == e.score && x.1 == e.bound as u8 + 1)).map_or(other(), |x| x.2)
    }
    pub(crate) fn stored(key: u64, score: i32, bound: Bound, r: Ret) {
        let Some(t) = t().filter(|t| t.on) else { return };
        let v = t.table.entry(key).or_insert([(0, 0, ret(OTHER, 0, 0)); 4]);
        let b = bound as u8 + 1;
        if let Some(x) = v.iter_mut().find(|x| x.0 == score && x.1 == b) { x.2 = r; return }
        v.rotate_right(1);
        v[0] = (score, b, r);
    }
    /// A position that was evaluated: kept by reservoir per ply while a replay is collecting.
    pub(crate) fn visit(board: &Board, key: u64, ply: usize) {
        let Some(t) = t().filter(|t| t.collect && ply > 0 && ply < 64) else { return };
        for w in t.watch.iter_mut().filter(|w| w.0 == key && w.1.is_empty()) { w.1 = crate::tune::board_to_fen(board) }
        if t.target.is_some() && t.target != t.under { return }
        let c = &mut t.seen[ply][board.side_to_move as usize];
        c.n += 1;
        let n = c.n;
        const K: usize = 12;
        if c.v.iter().any(|s| s.key == key) { return }
        if c.v.len() < K { c.v.push(Seen { key, fen: crate::tune::board_to_fen(board) }); return }
        let r = crate::tt::splitmix64(&mut t.rng) % n;
        if (r as usize) < K { t.seen[ply][board.side_to_move as usize].v[r as usize] = Seen { key, fen: crate::tune::board_to_fen(board) } }
    }
    pub(crate) fn root(mv: Move, score: i32) {
        let r = child(Some(mv));
        let Some(t) = t().filter(|t| t.on) else { return };
        match t.root.iter_mut().find(|x| x.0 == mv) { Some(x) => *x = (mv, score, r), None => t.root.push((mv, score, r)) }
    }
    pub(crate) fn iteration(d: i32, score: i32, mv: Option<Move>, nodes: u64) {
        if let Some(t) = t().filter(|t| t.collect && t.target.is_some()) {
            // The last iteration that evaluated something new under this move for either side (a later one may live off stored scores).
            let new = std::mem::replace(&mut t.seen, fresh());
            if t.last.is_empty() || (0..2).all(|c| new.iter().any(|p| p[c].v.len() > 1)) { t.last = new }
        }
        if let (Some(t), Some(mv)) = (t(), mv) { t.iters.push(Iter { d, score, mv, nodes, moves: t.root.clone() }) }
    }
    #[inline(always)]
    pub(crate) fn push(mv: Move) -> i32 { t().map_or(0, |t| { t.under = Some(mv); t.push.iter().filter(|x| x.0 == mv).map(|x| x.1).sum() }) }
    /// The last hidden layer of the evaluation just made.
    #[inline(always)]
    pub(crate) fn hidden(b: usize, z2: &[f32; 32], skip: f32) {
        let Some(t) = t() else { return };
        t.phi.b = b;
        for (o, z) in t.phi.f.iter_mut().zip(z2) { let c = z.clamp(0.0, 1.0); *o = c * c }
        t.phi.f[32] = skip;
        t.phi.f[33] = 1.0;
    }
    fn dot(a: &[f32; PHI], b: &[f32; PHI]) -> f32 { a.iter().zip(b).map(|(x, y)| x * y).sum() }
    fn one(s: &Shift, board: &Board, key: u64, phi: &Phi) -> i32 {
        match s {
            Shift::Keys(v) => v.iter().filter(|x| x.0 == key).map(|x| x.1).sum(),
            Shift::Head(w, cap) => w.iter().filter(|w| w.b == phi.b).map(|w| dot(&w.f, &phi.f)).sum::<f32>().clamp(-cap, *cap).round() as i32,
            Shift::Near(v, root, rad) => {
                let s: i32 = v.iter().map(|(q, a)| { let d = q.iter().zip(&board.squares).filter(|(x, y)| x != y).count() as i32; a * (rad - d).max(0) / rad }).sum();
                if board.side_to_move == *root { s } else { -s }
            }
        }
    }
    /// Added to a fresh evaluation (the eval cache keeps the sum).
    #[inline(always)]
    pub(crate) fn shift(board: &Board, key: u64) -> i32 {
        let Some(t) = t() else { return 0 };
        if t.shifts.is_empty() { return 0 }
        let phi = t.phi;
        t.shifts.iter().map(|s| one(s, board, key, &phi)).sum()
    }

    // ---- experiments ----

    struct Run { iters: Vec<Iter> }
    impl Run {
        fn upto(&self, n: u64) -> Option<&Iter> { self.iters.iter().rev().find(|i| i.nodes <= n) }
    }
    struct Lab { board: Board, e: crate::hugebox::HugeBox<EngineState>, pos: String, root: Option<Color> }

    fn set_shift(s: &[Shift], p: &[(Move, i32)]) { let t = t().unwrap(); t.shifts = s.to_vec(); t.push = p.to_vec() }

    /// What a replay of one root move found.
    struct Replay { score: i32, line: Vec<Move>, leaf: Option<Leaf>, exact: bool, seen: Vec<[Cell; 2]>, ply: usize }
    #[derive(Clone)]
    struct Leaf { key: u64, phi: Phi, sq: [Option<Piece>; 64], same: bool, raw: i32, val: i32, fen: String }

    impl Lab {
        fn new() -> Self {
            init();
            QUIET_SEARCH.with(|q| q.set(true));
            let mut e = crate::hugebox::HugeBox::new(EngineState::new());
            e.set_hash(16);
            e.own_book = false;
            Lab { board: Board::new(), e, pos: String::new(), root: None }
        }
        fn go(&mut self, cmd: &str, track: bool, collect: bool) -> Run {
            self.e.clear_for_new_game();
            let pos = std::mem::take(&mut self.pos);
            handle_position(&pos, &mut self.board, &mut self.e);
            self.pos = pos;
            self.root = Some(self.board.side_to_move);
            let x = t().unwrap();
            (x.on, x.collect) = (track, collect);
            x.arena.clear(); x.table.clear(); x.root.clear(); x.iters.clear();
            if collect { for c in x.seen.iter_mut().flatten() { c.n = 0; c.v.clear() } }
            handle_go(cmd, &mut self.board, &mut self.e);
            let x = t().unwrap();
            (x.on, x.collect) = (false, false);
            Run { iters: std::mem::take(&mut x.iters) }
        }
        fn short(&mut self, s: &[Shift], p: &[(Move, i32)], n: u64) -> Option<Iter> {
            set_shift(s, p);
            let r = self.go(&format!("go nodes {n}"), false, false);
            r.upto(n).cloned()
        }
        /// Board, key and last layer at a position (no shift in force).
        fn leaf_at(&mut self, pos: &str, root: Color) -> Leaf {
            let mut b = Board::new();
            handle_position(pos, &mut b, &mut self.e);
            b.attach_nnue(self.e.active_net());
            let key = crate::tt::board_hash(&b, &self.e.zobrist);
            let raw = crate::eval::nnue_for_side(&b, b.nnue.as_ref().unwrap());
            Leaf { key, phi: t().unwrap().phi, sq: b.squares, same: b.side_to_move == root, raw, val: 0, fen: crate::tune::board_to_fen(&b) }
        }
        fn replay(&mut self, mv: Move, d: i32, base: &[Shift], cap: u64, collect: bool) -> Option<Replay> {
            set_shift(base, &[]);
            let r = self.go(&format!("go depth {d} nodes {cap} searchmoves {}", move_to_uci(mv)), true, collect);
            let it = r.iters.last().filter(|i| i.d == d)?.clone();
            let ret = it.moves.iter().find(|x| x.0 == mv)?.2;
            let (mut line, mut n, mut null) = (Vec::new(), ret.node, false);
            while n != NIL { let (m, next) = t().unwrap().arena[n as usize]; match m { Some(m) => line.push(m), None => null = true } n = next }
            let sign = if ret.len % 2 == 0 { 1 } else { -1 };
            let exact = ret.kind == EVAL && sign * ret.val == it.score;
            let seen = if collect { std::mem::replace(&mut t().unwrap().seen, (0..64).map(|_| Default::default()).collect()) } else { Vec::new() };
            set_shift(&[], &[]);
            let mut leaf = None;
            if ret.kind == EVAL && !null {
                let root = self.root.unwrap();
                let p = extend(&self.pos, &line);
                let mut l = self.leaf_at(&p, root);
                l.val = ret.val;
                if l.key == ret.key { leaf = Some(l) }
            }
            Some(Replay { score: it.score, line, leaf, exact, seen, ply: ret.len as usize })
        }
        fn random_leaf(&mut self, r: &Replay, rng: &mut u64) -> Option<Leaf> {
            let l = r.leaf.as_ref()?;
            let root = self.root.unwrap();
            let stm = if l.same { root } else { root.opposite() } as usize;
            for d in [0i32, 2, -2, 4, -4] {
                let p = r.ply as i32 + d;
                if !(1..64).contains(&p) { continue }
                let v: Vec<&Seen> = r.seen[p as usize][stm].v.iter().filter(|s| s.key != l.key).collect();
                if v.is_empty() { continue }
                let s = v[(crate::tt::splitmix64(rng) % v.len() as u64) as usize];
                let (key, fen) = (s.key, s.fen.clone());
                let mut x = self.leaf_at(&format!("position fen {fen}"), root);
                x.key = key;
                return Some(x);
            }
            None
        }
        /// Own search of a position reached by `line` from the root; score for the root's side.
        fn truth(&mut self, line: &[Move], n: u64) -> Option<i32> {
            set_shift(&[], &[]);
            let keep = self.pos.clone();
            let root = self.root;
            self.pos = extend(&keep, line);
            let r = self.go(&format!("go nodes {n}"), false, false);
            let same = self.board.side_to_move == root.unwrap();
            self.pos = keep;
            self.root = root;
            r.upto(n).map(|i| if same { i.score } else { -i.score })
        }
    }
    fn extend(pos: &str, line: &[Move]) -> String {
        let mut p = pos.to_string();
        if !line.is_empty() && !p.contains(" moves") { p.push_str(" moves") }
        for m in line { p.push(' '); p.push_str(&move_to_uci(*m)) }
        p
    }

    fn keys(a: Option<&Leaf>, b: Option<&Leaf>, d: i32) -> Shift {
        let mut v = Vec::new();
        for (l, x) in [(a, -d), (b, d)] { if let Some(l) = l { v.push((l.key, if l.same { x } else { -x })) } }
        Shift::Keys(v)
    }
    /// Smallest last-layer change that moves each leaf by its amount (a little ridge against twins).
    fn head(a: Option<&Leaf>, b: Option<&Leaf>, d: i32) -> Shift {
        let v: Vec<(Phi, f32)> = [(a, -d), (b, d)].iter().filter_map(|(l, x)| l.map(|l| (l.phi, if l.same { *x } else { -*x } as f32))).collect();
        let mut w = Vec::new();
        let scaled = |p: &Phi, c: f32| { let mut q = *p; q.f.iter_mut().for_each(|x| *x *= c); q };
        if v.len() == 2 && v[0].0.b == v[1].0.b {
            let (p, q) = (&v[0].0, &v[1].0);
            let (mut aa, mut bb, ab) = (dot(&p.f, &p.f), dot(&q.f, &q.f), dot(&p.f, &q.f));
            let r = 1e-3 * (aa + bb);
            aa += r; bb += r;
            let det = aa * bb - ab * ab;
            let (x, y) = (v[0].1, v[1].1);
            w.push(scaled(p, (x * bb - y * ab) / det));
            w.push(scaled(q, (y * aa - x * ab) / det));
        } else {
            for (p, x) in &v { w.push(scaled(p, x / dot(&p.f, &p.f))) }
        }
        // Parts in one bucket are summed in `one`, then bounded.
        Shift::Head(w, d.abs() as f32)
    }
    fn near(a: Option<&Leaf>, b: Option<&Leaf>, d: i32, root: Color, rad: i32) -> Shift {
        Shift::Near([(a, -d), (b, d)].iter().filter_map(|(l, x)| l.map(|l| (l.sq, *x))).collect(), root, rad)
    }

    fn mix(mut x: u64) -> u64 { crate::tt::splitmix64(&mut x) }

    /// `disc games SEED FROM TO NODES LONG FILE`: self-play, and one long search at roots six or more plies apart.
    fn games(a: &[&str]) {
        let n = |i: usize| a[i].parse::<u64>().unwrap();
        let (seed, from, to, nodes, long) = (n(0), n(1), n(2), n(3), n(4));
        let mut out = std::fs::OpenOptions::new().create(true).append(true).open(a[5]).unwrap();
        let mut lab = Lab::new();
        let mut e = crate::hugebox::HugeBox::new(EngineState::new());
        e.set_hash(16);
        for g in from..to {
            let mut rng = mix(mix(seed) ^ g);
            let mut b = Board::new();
            let mut ms: Vec<Move> = Vec::new();
            let mut v = Vec::new();
            loop {
                ms.clear();
                b.set_startpos();
                for _ in 0..8 + (rng & 1) {
                    b.generate_legal_moves(false, &mut v);
                    if v.is_empty() { break }
                    let m = v[(crate::tt::splitmix64(&mut rng) % v.len() as u64) as usize];
                    b.make_move(m);
                    ms.push(m);
                }
                e.clear_for_new_game();
                handle_position(&extend("position startpos", &ms), &mut b, &mut e);
                b.generate_legal_moves(false, &mut v);
                if !v.is_empty() && handle_go("go nodes 3000", &mut b, &mut e).is_some() && LAST_SEARCH_SCORE.with(|s| s.get()).abs() < 150 { break }
            }
            e.clear_for_new_game();
            let mut next = ms.len() + 2 + (crate::tt::splitmix64(&mut rng) % 6) as usize;
            let mut bad = 0;
            for ply in ms.len()..260 {
                let pos = extend("position startpos", &ms);
                handle_position(&pos, &mut b, &mut e);
                b.generate_legal_moves(false, &mut v);
                if v.is_empty() || b.halfmove_clock >= 90 || e.position_history.iter().filter(|h| Some(*h) == e.position_history.last()).count() >= 3 || crate::search::is_insufficient_material(&b) { break }
                t().unwrap().shifts.clear();
                let Some(u) = handle_go(&format!("go nodes {nodes}"), &mut b, &mut e) else { break };
                let s = LAST_SEARCH_SCORE.with(|s| s.get());
                if ply >= next && v.len() > 1 && s.abs() < 600 {
                    next = ply + 6 + (crate::tt::splitmix64(&mut rng) % 3) as usize;
                    lab.pos = pos.clone();
                    set_shift(&[], &[]);
                    let r = lab.go(&format!("go nodes {long}"), false, false);
                    let tr: Vec<String> = r.iters.iter().map(|i| format!("{}:{}:{}:{}", i.d, i.score, move_to_uci(i.mv), i.nodes)).collect();
                    writeln!(out, "{seed}-{g}|{ply}\t{pos}\t{}\t{}", crate::tune::board_to_fen(&b), tr.join(" ")).unwrap();
                }
                bad = if s.abs() > 700 { bad + 1 } else { 0 };
                if bad >= 4 { break }
                ms.push(parse_uci_move(&mut b, &u).unwrap());
            }
        }
    }

    const SHORT: u64 = 25_000;
    const LONG: u64 = 100_000;

    /// `disc arms FILE OUT PART PARTS SWITCH_PER_1000 NONE_PER_1000`; `disc arms2` runs the second experiment.
    fn arms(a: &[&str], two: bool) {
        let n = |i: usize| a[i].parse::<u64>().unwrap();
        let (part, parts, psw, pno) = (n(2), n(3), n(4), n(5));
        let mut out = std::fs::OpenOptions::new().create(true).append(true).open(a[1]).unwrap();
        let mut lab = Lab::new();
        for (i, line) in std::io::BufReader::new(std::fs::File::open(a[0]).unwrap()).lines().enumerate() {
            if i as u64 % parts != part { continue }
            let line = line.unwrap();
            let f: Vec<&str> = line.split('\t').collect();
            let tr: Vec<(i32, i32, &str, u64)> = f[3].split(' ').map(|x| { let v: Vec<&str> = x.split(':').collect(); (v[0].parse().unwrap(), v[1].parse().unwrap(), v[2], v[3].parse().unwrap()) }).collect();
            let (Some(s), Some(l)) = (tr.iter().rev().find(|x| x.3 <= SHORT), tr.iter().rev().find(|x| x.3 <= LONG)) else { continue };
            if l.1.abs() > 450 { continue }
            let h = mix(i as u64 ^ 0x77) % 1000;
            let kind = if s.2 == l.2 { if h >= pno { continue } "none" } else if l.1 - s.1 >= 50 { "rise" } else if h >= psw { continue } else if l.1 - s.1 <= -50 { "fall" } else { "flat" };
            lab.pos = f[1].to_string();
            let mut b = Board::new();
            handle_position(f[1], &mut b, &mut lab.e);
            let (ma, mb) = (parse_uci_move(&mut b, s.2).unwrap(), parse_uci_move(&mut b, l.2).unwrap());
            let mut o = format!("{}\t{kind}\tA={} B={} ds={} dl={} ss={} sl={}", f[0], s.2, l.2, s.0, l.0, s.1, l.1);
            let mut rng = mix(i as u64 ^ 0x1234);
            if two { second(&mut lab, ma, mb, &mut rng, &mut o) } else if kind == "none" { planted(&mut lab, ma, s.0, &mut rng, &mut o) } else { switch(&mut lab, ma, mb, s.0, l.0, kind == "rise", &mut rng, &mut o) }
            writeln!(out, "{o}").unwrap();
        }
    }

    fn put(o: &mut String, name: &str, r: Option<Iter>) -> Option<Move> {
        match &r { Some(i) => o.push_str(&format!(" {name}={}:{}:{}", move_to_uci(i.mv), i.score, i.d)), None => o.push_str(&format!(" {name}=-")) }
        r.map(|i| i.mv)
    }
    fn uci_line(l: &[Move]) -> String { l.iter().map(|m| move_to_uci(*m)).collect::<Vec<_>>().join(",") }
    fn say(o: &mut String, name: &str, r: &Option<Replay>) {
        match r {
            None => o.push_str(&format!(" {name}=fail")),
            Some(r) => o.push_str(&format!(" {name}={}:{}:{}:{}:{}", r.score, r.leaf.is_some() as u8, r.exact as u8, r.leaf.as_ref().map_or(0, |l| if l.same { l.val } else { -l.val }), uci_line(&r.line))),
        }
    }

    fn switch(lab: &mut Lab, a: Move, b: Move, ds: i32, dl: i32, rise: bool, rng: &mut u64, o: &mut String) {
        // The short search itself, with sources: the zero shift, and the leaves it really used.
        set_shift(&[], &[]);
        let r = lab.go(&format!("go nodes {SHORT}"), true, false);
        let it = r.upto(SHORT).cloned();
        put(o, "zero", it.clone());
        let (mut ka, mut kinds) = (Vec::new(), [9u8; 2]);
        if let Some(it) = &it {
            for (j, (m, d)) in [(a, -100), (b, 100)].iter().enumerate() {
                if let Some(x) = it.moves.iter().find(|x| x.0 == *m) {
                    kinds[j] = x.2.kind;
                    if x.2.kind == EVAL || x.2.kind == FUTILE { ka.push((x.2.key, if x.2.len % 2 == 0 { *d } else { -*d })) }
                }
            }
        }
        o.push_str(&format!(" skinds={},{}", kinds[0], kinds[1]));
        let ra = lab.replay(a, ds, &[], 400_000, true);
        let rb = lab.replay(b, ds, &[], 400_000, true);
        say(o, "ra", &ra);
        say(o, "rb", &rb);
        let (la, lb) = (ra.as_ref().and_then(|r| r.leaf.clone()), rb.as_ref().and_then(|r| r.leaf.clone()));
        let (ra, rb) = (ra, rb);
        let root = lab.root.unwrap();
        for d in [50, 100, 200, 400] { let x = lab.short(&[keys(la.as_ref(), lb.as_ref(), d)], &[], SHORT); put(o, &format!("P{d}"), x); }
        for d in [100, 200] { let x = lab.short(&[head(la.as_ref(), lb.as_ref(), d)], &[], SHORT); put(o, &format!("H{d}"), x); }
        let x = lab.short(&[near(la.as_ref(), lb.as_ref(), 100, root, 8)], &[], SHORT); put(o, "N100", x);
        let x = lab.short(&[Shift::Keys(ka)], &[], SHORT); put(o, "S100", x);
        for d in [50, 100, 200, 400] { let x = lab.short(&[], &[(a, -d), (b, d)], SHORT); put(o, &format!("T{d}"), x); }
        let mut first = None;
        for j in 0..4 {
            let (xa, xb) = (ra.as_ref().and_then(|r| lab.random_leaf(r, rng)), rb.as_ref().and_then(|r| lab.random_leaf(r, rng)));
            let (xa, xb) = (xa.as_ref(), xb.as_ref());
            for d in if j == 0 { &[100, 50, 200, 400][..] } else { &[100][..] } { let x = lab.short(&[keys(xa, xb, *d)], &[], SHORT); put(o, &format!("R{d}.{j}"), x); }
            for d in if j == 0 { &[100, 200][..] } else { &[100][..] } { let x = lab.short(&[head(xa, xb, *d)], &[], SHORT); put(o, &format!("HR{d}.{j}"), x); }
            if j < 2 { let x = lab.short(&[near(xa, xb, 100, root, 8)], &[], SHORT); put(o, &format!("NR100.{j}"), x); }
            if j == 0 { first = Some((keys(xa, xb, 100), head(xa, xb, 100))) }
        }
        // Were the leaves misjudged? Scores for the root's side.
        for (nm, r) in [("ta", &ra), ("tb", &rb)] {
            if let Some(r) = r { if r.leaf.is_some() { if let Some(v) = lab.truth(&r.line, 50_000) { o.push_str(&format!(" {nm}={v}")) } } }
        }
        if !rise { return }
        let (r0, h0) = first.unwrap();
        for (nm, s, p) in [("LP", vec![keys(la.as_ref(), lb.as_ref(), 100)], vec![]), ("LH", vec![head(la.as_ref(), lb.as_ref(), 100)], vec![]), ("LR", vec![r0], vec![]), ("LHR", vec![h0], vec![]), ("LT", vec![], vec![(a, -100), (b, 100)])] {
            let x = lab.short(&s, &p, LONG); put(o, nm, x);
        }
        let da = lab.replay(a, dl, &[], 600_000, false);
        let db = lab.replay(b, dl, &[], 600_000, false);
        say(o, "da", &da);
        say(o, "db", &db);
        // Again and again at the leaves that now hold the scores.
        for (nm, random) in [("I", false), ("IR", true)] { again(lab, nm, random, a, b, &[], rng, o) }
    }

    /// A leaf from a stored board; `val` = what the search read there, for the side to move.
    fn stored_leaf(lab: &mut Lab, key: u64, fen: &str) -> Leaf {
        let root = lab.root.unwrap();
        let mut l = lab.leaf_at(&format!("position fen {fen}"), root);
        l.key = key;
        l
    }
    /// The leaves the normal search itself used, against random evaluated positions of its last iteration under the same root move.
    fn second(lab: &mut Lab, a: Move, b: Move, rng: &mut u64, o: &mut String) {
        set_shift(&[], &[]);
        let it = lab.go(&format!("go nodes {SHORT}"), true, false).upto(SHORT).cloned();
        let Some(it) = it else { return };
        put(o, "zero", Some(it.clone()));
        let mut leaf: [Option<Leaf>; 2] = [None, None];
        let mut seen: [Vec<[Cell; 2]>; 2] = [Vec::new(), Vec::new()];
        let mut plies = [0usize; 2];
        for (j, m) in [a, b].into_iter().enumerate() {
            let Some(x) = it.moves.iter().find(|x| x.0 == m).copied() else { o.push_str(&format!(" k{j}=none")); continue };
            o.push_str(&format!(" k{j}={}:{}:{}", x.2.kind, x.1, x.2.len));
            plies[j] = x.2.len as usize;
            let t0 = t().unwrap();
            (t0.target, t0.watch) = (Some(m), vec![(x.2.key, String::new())]);
            t0.last = Vec::new();
            lab.go(&format!("go nodes {SHORT}"), true, true);
            let t0 = t().unwrap();
            t0.target = None;
            seen[j] = std::mem::take(&mut t0.last);
            let w = std::mem::take(&mut t0.watch);
            if (x.2.kind == EVAL || x.2.kind == FUTILE) && !w[0].1.is_empty() {
                let mut l = stored_leaf(lab, x.2.key, &w[0].1);
                l.val = l.raw;
                leaf[j] = Some(l);
            }
        }
        let root = lab.root.unwrap();
        let mut sets: Vec<(String, [Option<Leaf>; 2])> = vec![("S".into(), leaf.clone())];
        for k in 0..4 {
            let mut x: [Option<Leaf>; 2] = [None, None];
            for j in 0..2 {
                let Some(l) = &leaf[j] else { continue };
                let stm = if l.same { root } else { root.opposite() } as usize;
                // Nearest ply first, the same side to move (even distances).
                for d in (0..=30i32).flat_map(|i| [2 * i, -2 * i]) {
                    let p = plies[j] as i32 + d;
                    if !(1..64).contains(&p) || seen[j].is_empty() { continue }
                    let v: Vec<&Seen> = seen[j][p as usize][stm].v.iter().filter(|s| s.key != l.key).collect();
                    if v.is_empty() { continue }
                    let s = v[(crate::tt::splitmix64(rng) % v.len() as u64) as usize];
                    let (key, fen) = (s.key, s.fen.clone());
                    x[j] = Some(stored_leaf(lab, key, &fen));
                    break;
                }
            }
            sets.push((format!("R{k}"), x));
        }
        for (n, [x, y]) in &sets {
            let (x, y) = (x.as_ref(), y.as_ref());
            o.push_str(&format!(" {n}n={}", x.is_some() as u8 + y.is_some() as u8));
            for (m, s) in [("key", keys(x, y, 100)), ("key25", keys(x, y, 25)), ("key300", keys(x, y, 300)), ("d4", near(x, y, 100, root, 4)), ("d8", near(x, y, 100, root, 8)), ("head", head(x, y, 100))] {
                if n != "S" && n != "R0" && (m == "key25" || m == "key300") { continue }
                let r = lab.short(&[s], &[], SHORT); put(o, &format!("{n}{m}"), r);
            }
        }
        let r = lab.short(&[], &[(a, -100), (b, 100)], SHORT); put(o, "T", r);
        // The same boards with the value of an own 50k search in place of the net's (absolute label), at most 200 away.
        for (n, set) in sets.iter().take(2) {
            let mut v = Vec::new();
            for (j, l) in set.iter().enumerate() {
                let Some(l) = l else { continue };
                let fen = fen_of(l);
                let keep = std::mem::replace(&mut lab.pos, format!("position fen {fen}"));
                let keep_root = lab.root;
                set_shift(&[], &[]);
                let r = lab.go("go nodes 50000", false, false);
                lab.pos = keep;
                lab.root = keep_root;
                let Some(i) = r.upto(50_000) else { continue };
                let e = i.score - l.raw;
                o.push_str(&format!(" {n}err{j}={}", if l.same { e } else { -e }));
                v.push((l.key, e.clamp(-200, 200)));
            }
            let r = lab.short(&[Shift::Keys(v)], &[], SHORT); put(o, &format!("{n}label"), r);
        }
    }
    fn fen_of(l: &Leaf) -> String { l.fen.clone() }

    /// Up to 8 rounds: where the short search (under `base`) does not play `b`, move the leaf of what it plays down and that of `b` up.
    fn again(lab: &mut Lab, nm: &str, random: bool, a: Move, b: Move, base: &[Shift], rng: &mut u64, o: &mut String) {
        let with = |v: &Vec<(u64, i32)>| { let mut s = base.to_vec(); s.push(Shift::Keys(v.clone())); s };
        let mut v: Vec<(u64, i32)> = Vec::new();
        let (mut rounds, mut ok, mut last) = (0, 0, a);
        for k in 0..=8 {
            let Some(it) = lab.short(&with(&v), &[], SHORT) else { break };
            last = it.mv;
            if it.mv == b { ok = 1; break }
            if k == 8 { break }
            rounds = k + 1;
            for (m, d) in [(it.mv, -100), (b, 100)] {
                let Some(r) = lab.replay(m, it.d, &with(&v), 400_000, random) else { continue };
                let l = if random { lab.random_leaf(&r, rng) } else { r.leaf.clone() };
                let Some(l) = l else { continue };
                let x = if l.same { d } else { -d };
                match v.iter_mut().find(|e| e.0 == l.key) { Some(e) => e.1 = (e.1 + x).clamp(-300, 300), None => v.push((l.key, x)) }
            }
        }
        o.push_str(&format!(" {nm}={}:{ok}:{rounds}:{}", move_to_uci(last), v.len()));
    }

    fn planted(lab: &mut Lab, m: Move, d: i32, rng: &mut u64, o: &mut String) {
        let Some(rm) = lab.replay(m, d, &[], 400_000, false) else { return };
        say(o, "ra", &Some(Replay { leaf: rm.leaf.clone(), line: rm.line.clone(), seen: Vec::new(), ..rm }));
        let Some(l) = rm.leaf.clone() else { return };
        if let Some(v) = lab.truth(&rm.line, 50_000) { o.push_str(&format!(" ta={v}")) }
        for (nm, h) in [("k", false), ("h", true)] {
            let mk = |a: Option<&Leaf>, b: Option<&Leaf>, d: i32| if h { head(a, b, d) } else { keys(a, b, d) };
            let plant = mk(Some(&l), None, 200);
            let Some(it) = lab.short(&[plant.clone()], &[], SHORT) else { continue };
            o.push_str(&format!(" {nm}plant={}:{}:{}", move_to_uci(it.mv), it.score, it.d));
            if it.mv == m { continue }
            let (x, w) = (lab.replay(it.mv, it.d, &[plant.clone()], 400_000, true), lab.replay(m, it.d, &[plant.clone()], 400_000, true));
            let (lx, lw) = (x.as_ref().and_then(|r| r.leaf.clone()), w.as_ref().and_then(|r| r.leaf.clone()));
            o.push_str(&format!(" {nm}found={}", lw.as_ref().is_some_and(|w| w.key == l.key) as u8));
            for d in [100, 200] { let r = lab.short(&[plant.clone(), mk(lx.as_ref(), lw.as_ref(), d)], &[], SHORT); put(o, &format!("{nm}fix{d}"), r); }
            for j in 0..2 {
                let (xa, xb) = (x.as_ref().and_then(|r| lab.random_leaf(r, rng)), w.as_ref().and_then(|r| lab.random_leaf(r, rng)));
                let r = lab.short(&[plant.clone(), mk(xa.as_ref(), xb.as_ref(), 100)], &[], SHORT); put(o, &format!("{nm}rnd100.{j}"), r);
            }
            let r = lab.short(&[plant.clone()], &[(it.mv, -100), (m, 100)], SHORT); put(o, &format!("{nm}push100"), r);
        }
        thick(lab, m, rng, o);
    }

    /// A thick plant: the good move's leaf lowered by 200, again and again, until the short search leaves the move; then the repeated repair, blind.
    fn thick(lab: &mut Lab, m: Move, rng: &mut u64, o: &mut String) {
        let mut v: Vec<(u64, i32)> = Vec::new();
        for _ in 0..12 {
            let base = [Shift::Keys(v.clone())];
            let Some(it) = lab.short(&base, &[], SHORT) else { return };
            if it.mv != m {
                o.push_str(&format!(" iplant={}:{}:{} iboards={}", move_to_uci(it.mv), it.score, it.d, v.len()));
                again(lab, "iI", false, it.mv, m, &base, rng, o);
                again(lab, "iR", true, it.mv, m, &base, rng, o);
                return;
            }
            let Some(l) = lab.replay(m, it.d, &base, 400_000, false).and_then(|r| r.leaf) else { return };
            let x = if l.same { -200 } else { 200 };
            match v.iter_mut().find(|e| e.0 == l.key) { Some(e) => e.1 += x, None => v.push((l.key, x)) }
        }
        o.push_str(" iplant=- iboards=99");
    }

    pub(crate) fn command(cmd: &str) {
        let a: Vec<&str> = cmd.split_whitespace().skip(1).collect();
        match a.first() { Some(&"games") => games(&a[1..]), Some(&"arms") => arms(&a[1..], false), Some(&"arms2") => arms(&a[1..], true), _ => println!("disc games|arms") }
    }
}
