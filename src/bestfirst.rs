//! Experiment best-first-1228: a small top tree in memory over ordinary searches.
//! `bfroots`, `bfcurves` and `bflive` are offline tools; play is not changed.
use crate::movegen::move_to_uci;
use crate::search::{bf_deepen, bf_search, Leaf, Search};
use crate::tt::{board_hash, child_hash};
use crate::{Board, EngineState, Move, INF, MATE_SCORE, MAX_PLY};
use std::io::Write;

pub(crate) struct Rng(pub(crate) u64);
impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub(crate) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

pub(crate) fn win(x: i32) -> f64 {
    1.0 / (1.0 + (-(x.clamp(-3000, 3000) as f64) / 300.0).exp())
}

/// Value of a child position as seen by its parent (mates one ply further away).
pub(crate) fn up(s: i32) -> i32 {
    let lim = MATE_SCORE - MAX_PLY as i32;
    if s > lim { -(s - 1) } else if s < -lim { -(s + 1) } else { -s }
}

pub(crate) fn moves_of(b: &mut Board) -> Vec<Move> {
    let mut m = Vec::new();
    b.generate_legal_moves(false, &mut m);
    m
}

pub(crate) fn new_leaf(moves: Vec<Move>) -> Leaf {
    Leaf { moves, restricted: false, depth: 0, score: -INF, best: None }
}

/// Value fixed by the rules, if any: no moves, repetition, fifty moves.
fn terminal(b: &Board, moves: &[Move], rep: &[u64], key: u64) -> Option<i32> {
    if moves.is_empty() {
        return Some(if b.is_in_check(b.side_to_move) { -MATE_SCORE } else { 0 });
    }
    if b.halfmove_clock >= 100 || rep[..rep.len() - 1].contains(&key) || crate::search::is_insufficient_material(b) {
        return Some(0);
    }
    None
}

/// Cold search (fresh salt) of the position; the result of every iteration as (nodes, score, best).
pub(crate) fn curve(b: &mut Board, salt: u64, max: u64, e: &mut EngineState) -> Vec<(u64, i32, Option<Move>)> {
    let key = board_hash(b, &e.zobrist) ^ salt;
    let mv = moves_of(b);
    let mut rep = vec![key];
    if let Some(v) = terminal(b, &mv, &rep, key) {
        return vec![(1, v, None)];
    }
    e.tt.new_search();
    let mut s = bf_search(u64::MAX); // the first iteration always finishes
    let mut l = new_leaf(mv);
    let mut out = Vec::new();
    while l.depth < 64 && bf_deepen(b, key, &mut l, &mut s, e, &mut rep) {
        out.push((s.nodes, l.score, l.best));
        s.node_limit = max;
    }
    out
}

const GRID: [u64; 9] = [500, 1000, 2000, 4000, 8000, 16000, 32000, 64000, 128000];

fn at(c: &[(u64, i32, Option<Move>)], n: u64) -> (i32, Option<Move>) {
    let x = c.iter().rev().find(|x| x.0 <= n).unwrap_or(&c[0]);
    (x.1, x.2)
}

fn set(b: &mut Board, fen: &str, e: &EngineState) {
    b.set_fen(fen);
    b.attach_nnue(e.active_net());
}

pub(crate) fn handle(cmd: &str, board: &mut Board, e: &mut EngineState) {
    let t: Vec<&str> = cmd.split_whitespace().collect();
    match t[0] {
        "bfroots" => roots(t[1], t[2].parse().unwrap(), t[3], board, e),
        "bfcurves" => curves(t[1], t[2].parse().unwrap(), t[3].parse().unwrap(), t[4], board, e),
        "bflive" => live(&t, board, e),
        _ => println!("unknown"),
    }
}

/// One position per book line: 4 to 60 plies of 3000-node play, with a random move now and then.
fn roots(book: &str, n: usize, out: &str, b: &mut Board, e: &mut EngineState) {
    let text = std::fs::read_to_string(book).unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut r = Rng(1228);
    let mut f = std::fs::File::create(out).unwrap();
    let mut done = 0;
    while done < n {
        let l = lines[r.below(lines.len())];
        let mut p: Vec<&str> = l.split(';').next().unwrap().split_whitespace().take(4).collect();
        p.extend(["0", "1"]);
        let fen = p.join(" ");
        set(b, &fen, e);
        let plies = 4 + r.below(57);
        let mut hist = String::new();
        let mut last = 0;
        let mut ok = true;
        for _ in 0..plies {
            let c = curve(b, r.next(), 3000, e);
            let Some(mut m) = c.last().unwrap().2 else { ok = false; break };
            last = c.last().unwrap().1;
            if r.below(12) == 0 {
                let ms = moves_of(b);
                m = ms[r.below(ms.len())];
            }
            b.make_move(m);
            hist += " ";
            hist += &move_to_uci(m);
        }
        if ok && last.abs() < 500 && moves_of(b).len() > 1 && b.halfmove_clock < 60 {
            writeln!(f, "{fen};{}", hist.trim()).unwrap();
            done += 1;
        }
    }
}

pub(crate) fn load(line: &str, b: &mut Board, e: &EngineState) {
    let (fen, ms) = line.split_once(';').unwrap();
    set(b, fen, e);
    for m in ms.split_whitespace() {
        let mv = crate::movegen::parse_uci_move(b, m).unwrap();
        b.make_move(mv);
    }
}

fn curves(file: &str, part: usize, parts: usize, out: &str, b: &mut Board, e: &mut EngineState) {
    let text = std::fs::read_to_string(file).unwrap();
    let mut f = std::fs::File::create(out).unwrap();
    for (i, line) in text.lines().enumerate().filter(|x| x.0 % parts == part) {
        load(line, b, e);
        let mut r = Rng(i as u64 + 77);
        e.clear_histories();
        let ord = curve(b, r.next(), 1_000_000, e);
        let mut o = format!("R {i}\n");
        for c in &ord {
            o += &format!("O {} {} {}\n", c.0, c.1, c.2.map(move_to_uci).unwrap_or_default());
        }
        // Nodes: id parent uci then the grid of searches A and B, scores for the side to move there.
        let mut id = 0;
        grow(b, 0, 0, &ord, &mut r, e, &mut o, &mut id, true);
        writeln!(f, "{}E", o).unwrap();
    }
}

/// Children worth keeping: best moves of the position's own iterations (latest first), then the
/// best by a 300-node search of each. Each is searched twice (A, B with noise) and grown in turn.
fn grow(b: &mut Board, parent: usize, ply: usize, own: &[(u64, i32, Option<Move>)], r: &mut Rng, e: &mut EngineState, o: &mut String, id: &mut usize, judge: bool) {
    let k = [6, 4, 3, 3][ply];
    let max = [128_000, 32_000, 16_000, 8_000][ply];
    let mut pick: Vec<Move> = Vec::new();
    for c in own.iter().rev() {
        if let Some(m) = c.2 {
            if !pick.contains(&m) && pick.len() < k - 1 {
                pick.push(m);
            }
        }
    }
    let mut rest = Vec::new();
    for m in moves_of(b) {
        if !pick.contains(&m) {
            let u = b.make_move(m);
            rest.push((curve(b, r.next(), 300, e).last().unwrap().1, m));
            b.undo_move(m, u);
        }
    }
    rest.sort_by_key(|x| x.0);
    pick.extend(rest.iter().map(|x| x.1).take(k - pick.len().min(k)));
    for m in pick {
        let u = b.make_move(m);
        *id += 1;
        let me = *id;
        let a = curve(b, r.next(), max, e);
        crate::evalcache::NOISE.store(3, std::sync::atomic::Ordering::Relaxed);
        let bb = curve(b, r.next(), max, e);
        crate::evalcache::NOISE.store(0, std::sync::atomic::Ordering::Relaxed);
        *o += &format!("N {me} {parent} {}", move_to_uci(m));
        for c in [&a, &bb] {
            for g in GRID.iter().filter(|g| **g <= max) {
                *o += &format!(" {}", at(c, *g).0);
            }
        }
        if judge {
            let j = curve(b, r.next(), 2_000_000, e);
            *o += &format!(" J {}", -j.last().unwrap().1);
        }
        *o += "\n";
        if ply < 3 && a[0].2.is_some() {
            grow(b, me, ply + 1, &a, r, e, o, id, false);
        }
        b.undo_move(m, u);
    }
}

struct Node {
    path: Vec<Move>,
    leaf: Leaf,
    kids: Option<(usize, usize)>, // best move's position, the other moves here (usize::MAX = none)
    val: i32,
    spent: u64,
    cost: f64,
    delta: f64,
    fixed: bool,
    /// The rest after a split, not searched for itself yet: `val` is a guess below its bound.
    guess: bool,
}

#[derive(Clone)]
struct Arm {
    rule: char,  // o ordinary, b best-first minimax, v value of information, e equal shares, r random
    start: f64,  // share of the nodes for the ordinary search first
    split: f64,  // a leaf is split once it has had this share of the nodes
    sigma: f64,  // multiplier of the learned uncertainty
    gap: i32,    // guess of how far the other moves are below the best
    safe: bool,  // play the move with the most nodes, not the best value
    scale: f64,  // nodes, relative to the budget
    lam: f64,    // conspiracy rule: 0 sibling errors shared, 1 independent
    stop: f64,   // conspiracy rule: stop when a change of move is less likely than this
}

struct Tree {
    n: Vec<Node>,
}

impl Tree {
    fn refresh(&mut self, i: usize) -> i32 {
        if let Some((a, z)) = self.n[i].kids {
            let mut v = up(self.refresh(a));
            if z != usize::MAX {
                v = v.max(self.refresh(z));
            }
            self.n[i].val = v;
        }
        self.n[i].val
    }
    fn principal(&self) -> usize {
        let mut i = 0;
        while let Some((a, z)) = self.n[i].kids {
            i = if z == usize::MAX || up(self.n[a].val) >= self.n[z].val { a } else { z };
        }
        i
    }
    /// The root's options as nodes: the best moves split off, then the rest.
    fn options(&self) -> Vec<(usize, bool)> {
        let (mut v, mut i) = (Vec::new(), 0);
        while let Some((a, z)) = self.n[i].kids {
            v.push((a, true));
            if z == usize::MAX {
                return v;
            }
            i = z;
        }
        v.push((i, false));
        v
    }
    fn effort(&self, i: usize) -> u64 {
        let k = self.n[i].kids.map_or(0, |(a, z)| self.effort(a) + if z == usize::MAX { 0 } else { self.effort(z) });
        self.n[i].spent + k
    }
    /// The move with the best value, or (`safe`) the one that had the most nodes.
    fn choice(&self, safe: bool) -> Option<Move> {
        let o = self.options();
        if safe && o.len() > 1 {
            let m = o.iter().filter(|x| x.1).max_by_key(|x| self.effort(x.0)).unwrap().0;
            return self.n[m].path.last().copied();
        }
        let mut best = (i32::MIN, None);
        for (i, child) in o {
            let x = &self.n[i];
            let v = if child { up(x.val) } else { x.val };
            let m = if child { x.path.last().copied() } else { x.leaf.best };
            if v > best.0 && m.is_some() && !(x.guess && !child) {
                best = (v, m);
            }
        }
        best.1
    }
}

/// s.d. of what a value still changes, by finished depth (from the stored curves), in cp.
fn sigma(d: i32) -> f64 {
    let t = SIGMA.lock().unwrap();
    t[(d.max(0) as usize).min(t.len() - 1)]
}
static SIGMA: std::sync::Mutex<Vec<f64>> = std::sync::Mutex::new(Vec::new());

const Q: [(f64, f64); 7] = [(-2.0, 0.054), (-1.3, 0.111), (-0.65, 0.2), (0.0, 0.27), (0.65, 0.2), (1.3, 0.111), (2.0, 0.054)];

fn voi_pick(t: &Tree, arm: &Arm) -> Option<usize> {
    // Window (lo, hi) each node's value passes through on its way to its root option.
    let opts = t.options();
    let vals: Vec<f64> = opts.iter().map(|&(i, c)| if c { up(t.n[i].val) as f64 } else { t.n[i].val as f64 }).collect();
    let bi = (0..vals.len()).fold(0, |a, i| if vals[i] > vals[a] { i } else { a });
    let second = vals.iter().enumerate().filter(|x| x.0 != bi).map(|x| *x.1).fold(f64::MIN, f64::max);
    let (mut best, mut pick) = (1e-6, None);
    for (k, &(i, c)) in opts.iter().enumerate() {
        // stack: node, sign to the root's view, lo, hi (root's view)
        let mut st = vec![(i, if c { -1.0 } else { 1.0 }, -1e9f64, 1e9f64)];
        while let Some((j, sg, lo, hi)) = st.pop() {
            let x = &t.n[j];
            if let Some((a, z)) = x.kids {
                if z == usize::MAX {
                    st.push((a, -sg, lo, hi));
                } else {
                    for (me, o, ms) in [(a, t.n[z].val as f64 * sg, -sg), (z, up(t.n[a].val) as f64 * sg, sg)] {
                        // The mover takes the maximum in his view.
                        let (l, h) = if sg > 0.0 { (o.max(lo).min(hi), hi) } else { (lo, o.min(hi).max(lo)) };
                        st.push((me, ms, l, h));
                    }
                }
                continue;
            }
            if x.fixed {
                continue;
            }
            let s = arm.sigma * (0.7 * sigma(x.leaf.depth) + 0.5 * x.delta);
            let mut gain = 0.0;
            for (z, w) in Q {
                let v = (x.val as f64 * sg + s * z).clamp(lo, hi);
                gain += w * if k == bi { (second - v).max(0.0) } else { (v - vals[bi]).max(0.0) };
            }
            let g = gain / x.cost.max(30.0);
            if g > best {
                best = g;
                pick = Some(j);
            }
        }
    }
    pick
}

/// Probability that node `j`'s value (its mover's view) is above (`hi`) or below `x`.
fn cross(t: &Tree, arm: &Arm, full: f64, j: usize, x: f64, hi: bool, p: &mut [f64]) -> f64 {
    let n = &t.n[j];
    let v = match n.kids {
        None if n.fixed || n.val.abs() > 20_000 => ((n.val as f64 > x) == hi) as i32 as f64,
        None if arm.rule == 'n' => 0.01,
        None => {
            let s = arm.sigma * crate::conspiracy::scale(if n.guess { 0 } else { n.leaf.depth }, full, n.val, n.delta);
            let m = if hi { x - n.val as f64 } else { n.val as f64 - x };
            if m >= 0.0 { 0.5 * (-m / s).exp() } else { 1.0 - 0.5 * (m / s).exp() }
        }
        Some((a, z)) => {
            let pa = cross(t, arm, full, a, -x, !hi, p);
            let pz = if z == usize::MAX { if hi { 0.0 } else { 1.0 } } else { cross(t, arm, full, z, x, hi, p) };
            if hi { either(pa, pz, arm.lam) } else { pa * pz }
        }
    };
    p[j] = v;
    v
}
fn either(a: f64, b: f64, lam: f64) -> f64 {
    let h = |p: f64| -(1.0 - p.min(0.999_999)).ln();
    let (x, y) = (h(a).max(h(b)), h(a).min(h(b)));
    1.0 - (-(x + lam * y)).exp()
}

/// The conspiracy rule: P(the root's move changes), and the unsettled leaf most likely to be
/// part of such a change, per node of the cost of its next iteration.
fn consp_pick(t: &Tree, arm: &Arm, full: f64) -> (f64, Option<usize>) {
    let opts = t.options();
    let view = |&(i, c): &(usize, bool)| if c { up(t.n[i].val) as f64 } else { t.n[i].val as f64 };
    let bi = (0..opts.len()).fold(0, |a, i| if view(&opts[i]) > view(&opts[a]) { i } else { a });
    if opts.len() < 2 {
        return (1.0, None);
    }
    let v1 = view(&opts[bi]);
    let v2 = opts.iter().enumerate().filter(|x| x.0 != bi).map(|x| view(x.1)).fold(f64::MIN, f64::max);
    let x = (v1 + v2) / 2.0;
    let mut p = vec![0.0; t.n.len()];
    let mut keep = 1.0;
    let mut hz: Vec<f64> = Vec::new();
    for (k, &(i, c)) in opts.iter().enumerate() {
        // The best falls below x, or another rises above it.
        let hi = k != bi;
        let q = if c { cross(t, arm, full, i, -x, !hi, &mut p) } else { cross(t, arm, full, i, x, hi, &mut p) };
        hz.push(q);
        if k == bi { keep *= 1.0 - q }
    }
    let rest = hz.iter().enumerate().filter(|y| y.0 != bi).fold(0.0, |a, y| either(a, *y.1, arm.lam));
    keep *= 1.0 - rest;
    let (mut best, mut pick) = (0.0, None);
    for (k, &(i, c)) in opts.iter().enumerate() {
        let hi = k != bi;
        let w = if k == bi || hz[k] >= rest * 0.999 { 1.0 } else { arm.lam.max(0.01) };
        let mut st = vec![(i, if c { !hi } else { hi }, w * keep / (1.0 - hz[k]).max(1e-6))];
        while let Some((j, h, d)) = st.pop() {
            let n = &t.n[j];
            if let Some((a, z)) = n.kids {
                if z == usize::MAX {
                    st.push((a, !h, d));
                } else if h {
                    // One of the two is enough.
                    let (wa, wz) = if p[a] >= p[z] { (1.0, arm.lam.max(0.01)) } else { (arm.lam.max(0.01), 1.0) };
                    st.push((a, !h, d * wa * (1.0 - p[j]) / (1.0 - p[a]).max(1e-6)));
                    st.push((z, h, d * wz * (1.0 - p[j]) / (1.0 - p[z]).max(1e-6)));
                } else {
                    st.push((a, !h, d * p[z]));
                    st.push((z, h, d * p[a]));
                }
                continue;
            }
            if n.fixed || n.leaf.depth >= 64 {
                continue;
            }
            let g = p[j] * (1.0 - p[j]) * d / n.cost.max(30.0);
            if g > best {
                best = g;
                pick = Some(j);
            }
        }
    }
    (1.0 - keep, pick)
}

/// Search the position by the arm's rule; the move, the nodes used and the size of the top tree.
fn play(b: &mut Board, salt: u64, budget: u64, arm: &Arm, r: &mut Rng, e: &mut EngineState) -> (Option<Move>, u64, usize) {
    let limit = (budget as f64 * arm.scale) as u64;
    let rootkey = board_hash(b, &e.zobrist) ^ salt;
    e.clear_histories();
    e.tt.new_search();
    let mut s: Search = bf_search(limit);
    let root = Node { path: vec![], leaf: new_leaf(moves_of(b)), kids: None, val: 0, spent: 0, cost: 30.0, delta: 0.0, fixed: false, guess: false };
    let mut t = Tree { n: vec![root] };
    let start = (limit as f64 * arm.start) as u64;
    let split = (limit as f64 * arm.split) as u64;
    let mut idle = 0;
    let full = crate::conspiracy::fullness_of(b);
    while s.nodes < limit && idle < 200 && t.n.len() < 20_000 {
        t.refresh(0);
        let i = if arm.rule == 'o' || s.nodes < start {
            0
        } else {
            let leaves = |t: &Tree| (0..t.n.len()).filter(|&j| t.n[j].kids.is_none() && !t.n[j].fixed).collect::<Vec<_>>();
            match arm.rule {
                'b' => t.principal(),
                'c' | 'n' => {
                    let (p, j) = consp_pick(&t, arm, full);
                    if p < arm.stop { break }
                    j.unwrap_or_else(|| t.principal())
                }
                'v' => voi_pick(&t, arm).unwrap_or_else(|| t.principal()),
                'e' => match leaves(&t).into_iter().min_by_key(|&j| t.n[j].spent) { Some(j) => j, None => break },
                _ => { let l = leaves(&t); if l.is_empty() { break } l[r.below(l.len())] }
            }
        };
        if t.n[i].fixed || (t.n[i].leaf.depth >= 64 && arm.rule != 'o') {
            // A settled leaf at the end of the principal line: work anywhere else.
            idle += 1;
            let l: Vec<usize> = (0..t.n.len()).filter(|&j| t.n[j].kids.is_none() && !t.n[j].fixed && t.n[j].leaf.depth < 64).collect();
            if l.is_empty() { break }
            let j = l[r.below(l.len())];
            if !step(b, rootkey, &mut t, j, &mut s, e) { break }
            continue;
        }
        if t.n[i].leaf.depth >= 64 { break }
        // Before a leaf goes past its share, split off its best move.
        if arm.rule != 'o' && s.nodes >= start && t.n[i].leaf.best.is_some() && !t.n[i].guess && t.n[i].spent >= split && t.n[i].path.len() < 40 {
            idle += 1;
            let x = &t.n[i];
            let m = x.leaf.best.unwrap();
            let (d, v, cost) = (x.leaf.depth, x.leaf.score, x.cost);
            let mut path = x.path.clone();
            let mut rest: Vec<Move> = x.leaf.moves.clone();
            rest.retain(|y| *y != m);
            let restpath = path.clone();
            path.push(m);
            let (key, mut rep) = walk(b, rootkey, &path, e);
            let mv = moves_of(b);
            let fixed = terminal(b, &mv, &rep, key);
            unwalk(b, &path, &mut rep);
            let mut l = new_leaf(mv);
            l.depth = d - 1;
            l.score = up(v);
            let kid = Node { path, leaf: l, kids: None, val: fixed.unwrap_or(up(v)), spent: split / 2, cost: cost * 0.7, delta: x.delta, fixed: fixed.is_some(), guess: false };
            let delta = x.delta;
            t.n.push(kid);
            let a = t.n.len() - 1;
            let z = if rest.is_empty() { usize::MAX } else {
                let mut l = new_leaf(rest);
                l.restricted = true;
                l.depth = (d - 1).max(0);
                l.score = v - arm.gap;
                t.n.push(Node { path: restpath, leaf: l, kids: None, val: v - arm.gap, spent: 0, cost, delta, fixed: false, guess: true });
                t.n.len() - 1
            };
            t.n[i].kids = Some((a, z));
            continue;
        }
        idle = 0;
        if !step(b, rootkey, &mut t, i, &mut s, e) { break }
    }
    t.refresh(0);
    (t.choice(arm.safe), s.nodes, t.n.len())
}

thread_local! { static UNDO: std::cell::RefCell<Vec<crate::Undo>> = const { std::cell::RefCell::new(Vec::new()) }; }

fn walk(b: &mut Board, rootkey: u64, path: &[Move], e: &EngineState) -> (u64, Vec<u64>) {
    let mut key = rootkey;
    let mut rep = vec![key];
    for &m in path {
        let u = b.make_move(m);
        key = child_hash(key, b, m, u, &e.zobrist);
        rep.push(key);
        UNDO.with(|x| x.borrow_mut().push(u));
    }
    (key, rep)
}

fn unwalk(b: &mut Board, path: &[Move], _rep: &mut Vec<u64>) {
    for &m in path.iter().rev() {
        let u = UNDO.with(|x| x.borrow_mut().pop().unwrap());
        b.undo_move(m, u);
    }
}

fn step(b: &mut Board, rootkey: u64, t: &mut Tree, i: usize, s: &mut Search, e: &mut EngineState) -> bool {
    let path = std::mem::take(&mut t.n[i].path);
    let (key, mut rep) = walk(b, rootkey, &path, e);
    let x = &mut t.n[i];
    let before = s.nodes;
    if x.leaf.depth < 1 || !path.is_empty() {
        s.killers = [[None; 2]; MAX_PLY];
    }
    let ok = bf_deepen(b, key, &mut x.leaf, s, e, &mut rep);
    unwalk(b, &path, &mut rep);
    x.path = path;
    let used = s.nodes - before;
    x.spent += used;
    if ok {
        x.delta = if x.leaf.depth <= 1 { 0.0 } else { ((x.leaf.score - x.val).abs() as f64).min(200.0) };
        x.val = x.leaf.score;
        x.cost = used as f64 * 1.5;
        x.guess = false;
    }
    ok
}

/// bflive <roots> <part> <parts> <out> <budget> <judge nodes> <first> <count> <sigma file> <arms...>
/// An arm: rule,start,split,sigma,gap,scale
fn live(t: &[&str], b: &mut Board, e: &mut EngineState) {
    let (part, parts): (usize, usize) = (t[2].parse().unwrap(), t[3].parse().unwrap());
    let (budget, jn): (u64, u64) = (t[5].parse().unwrap(), t[6].parse().unwrap());
    let (first, count): (usize, usize) = (t[7].parse().unwrap(), t[8].parse().unwrap());
    *SIGMA.lock().unwrap() = std::fs::read_to_string(t[9]).unwrap().split_whitespace().map(|x| x.parse().unwrap()).collect();
    let arms: Vec<Arm> = t[10..].iter().map(|a| {
        let p: Vec<&str> = a.split(',').collect();
        let g = |i: usize| p[i].parse::<f64>().unwrap();
        Arm { rule: p[0].chars().next().unwrap().to_ascii_lowercase(), safe: p[0].chars().next().unwrap().is_uppercase(), start: g(1), split: g(2), sigma: g(3), gap: g(4) as i32, scale: g(5), lam: if p.len() > 6 { g(6) } else { 0.1 }, stop: if p.len() > 7 { g(7) } else { 0.0 } }
    }).collect();
    if std::path::Path::new("coef2.txt").exists() { crate::conspiracy::load_coef("coef2.txt"); }
    let text = std::fs::read_to_string(t[1]).unwrap();
    let mut f = std::fs::File::create(t[4]).unwrap();
    for (i, line) in text.lines().enumerate().skip(first).take(count).filter(|x| x.0 % parts == part) {
        load(line, b, e);
        let mut r = Rng(i as u64 + 999);
        let fall = moves_of(b)[0];
        let got: Vec<(Move, u64, usize)> = arms.iter().map(|a| {
            let salt = r.next();
            let (m, n, k) = play(b, salt, budget, a, &mut r, e);
            (m.unwrap_or(fall), n, k)
        }).collect();
        let mut uniq: Vec<Move> = Vec::new();
        for g in &got {
            if !uniq.contains(&g.0) { uniq.push(g.0); }
        }
        let mut val = vec![0.0; uniq.len()];
        if uniq.len() > 1 {
            for (k, m) in uniq.iter().enumerate() {
                e.clear_histories();
                let u = b.make_move(*m);
                let c = curve(b, r.next(), jn, e);
                b.undo_move(*m, u);
                val[k] = win(-c.last().unwrap().1);
            }
        }
        let top = val.iter().cloned().fold(0.0, f64::max);
        let mut o = format!("{i}");
        for g in &got {
            let k = uniq.iter().position(|m| *m == g.0).unwrap();
            o += &format!(" {} {:.5} {} {}", move_to_uci(g.0), top - val[k], g.1, g.2);
        }
        writeln!(f, "{o}").unwrap();
    }
}
