//! Root/PV move-ordering prior: upper bounds from an oracle (experiment branch
//! policy-prior-1223, never for main).
//!
//! `ppolicy <depth> <tt-depth> <arm>... | position ...` runs each arm from a
//! cleared engine and prints one line per arm. Arm = `source:scope:acc:flags`
//!   source n = none
//!          s = per-node search: the best move of a separate search of the same
//!              node, 2 plies deeper (`z`: to the same depth), by an engine with its own TT, histories,
//!              eval cache and node count
//!          t = read-only TT of a `tt-depth` search of the root position
//!          p = a real policy net, asked through a pipe (`PP_SRV`: command, FEN lines
//!              in, `uci:permille ...` out, best first)
//!   scope  0 = nowhere (the oracle still runs at root + PV and is ignored: control)
//!          1 = root, 2 = root + PV nodes, 3 = all nodes (source t only)
//!          4 = PV nodes only
//!   acc    percent of nodes where the prior is right (a random other move elsewhere)
//!   minp   (5th field) permille: source p speaks only when its top move has this much
//!   flags  1 = only at nodes with no TT move
//!          2 = order unchanged, but no singular search where the prior differs
//!              from the TT move (control for the arms' lost singular searches)
//!          4 = history bonus x 1.01 (no-op noise arm)
//!          8 = the prior's move goes after the TT move
//! The prior's move is searched first, ahead of the TT move, unless flagged.
use super::*;
use crate::search::Oracle;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

#[derive(Copy, Clone, PartialEq, Eq)]
pub(crate) enum Src { None, Search, Table, Pipe }

#[derive(Copy, Clone)]
pub(crate) struct Cfg { pub src: Src, pub scope: u8, pub acc: u64, pub flags: u8, pub margin: i32, pub minp: i32 }

/// Per depth bucket (1-3, 4-7, 8+): PV nodes finished with a proven best move.
#[derive(Clone, Default)]
pub(crate) struct Stats {
    pub pv: [u64; 3],
    pub pv_first: [u64; 3],
    pub pv_nott: [u64; 3],
    pub pv_nott_first: [u64; 3],
    pub agree: [[u64; 4]; 2],
    pub root: u64,
    pub root_first: u64,
    pub asked: u64,
    pub found: u64,
    pub differs: u64,
    pub oracle_nodes: u64,
}

pub(crate) struct State {
    pub engine: Option<Box<EngineState>>,
    pub cache: HashMap<u64, (i32, Move)>,
    pub table: Option<TransTable>,
    pub policy: HashMap<u64, (i32, Move)>,
    pub pipe: Option<(std::process::ChildStdin, std::io::BufReader<std::process::ChildStdout>)>,
    pub st: Stats,
}

thread_local! {
    pub(crate) static CFG: Cell<Cfg> = const { Cell::new(Cfg { src: Src::None, scope: 0, acc: 100, flags: 0, margin: 2, minp: 0 }) };
    /// Set while the oracle searches: no hooks, no counters.
    pub(crate) static INSIDE: Cell<bool> = const { Cell::new(false) };
    pub(crate) static STATS_ON: Cell<bool> = const { Cell::new(false) };
    pub(crate) static STATE: RefCell<State> = RefCell::new(State {
        engine: None, cache: HashMap::new(), table: None, policy: HashMap::new(), pipe: None, st: Stats::default(),
    });
}

/// The no-op noise arm; never inside the oracle's own search.
#[inline(always)]
pub(crate) fn noisy() -> bool {
    CFG.with(|c| c.get().flags & 4 != 0) && !INSIDE.with(|i| i.get())
}

fn bucket(d: i32) -> usize { if d <= 3 { 0 } else if d <= 7 { 1 } else { 2 } }

pub(crate) fn parse(arm: &str) -> Cfg {
    let p: Vec<&str> = arm.split(':').collect();
    let n = |i: usize, d: u64| p.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    Cfg {
        src: match p[0] { "s" | "z" => Src::Search, "t" => Src::Table, "p" => Src::Pipe, _ => Src::None },
        scope: n(1, 0) as u8, acc: n(2, 100), flags: n(3, 0) as u8, margin: if p[0] == "z" { 0 } else { 2 }, minp: n(4, 0) as i32,
    }
}

/// The prior for a node, if this arm uses it here. `moves` = the legal moves.
pub(crate) fn prior(board: &Board, key: u64, depth: i32, pv: bool, root: bool, rep: &[u64], tt_move: Option<Move>, moves: &[Move]) -> Oracle {
    let c = CFG.with(|c| c.get());
    let mut off = Oracle { first: None, no_singular: false, after_tt: false, said: None };
    if INSIDE.with(|i| i.get()) || !(pv || root || c.scope == 3) {
        return off;
    }
    if c.src == Src::None { return off; }
    let here = match c.scope { 1 => root, 2 => pv || root, 3 => true, 4 => pv && !root, _ => false };
    if !here && c.scope != 0 { return off; }
    let mut mv = match c.src {
        Src::Search => searched(board, key, depth + c.margin, rep),
        Src::Table => STATE.with(|s| s.borrow().table.as_ref().and_then(|t| t.probe(key)).filter(|e| e.depth as i32 >= depth).and_then(|e| e.best)),
        Src::Pipe => asked(board, key, moves).filter(|e| e.0 >= c.minp).map(|e| e.1),
        Src::None => None,
    }.filter(|m| moves.contains(m));
    STATE.with(|s| {
        let st = &mut s.borrow_mut().st;
        st.asked += 1;
        st.found += mv.is_some() as u64;
        st.differs += (mv.is_some() && mv != tt_move) as u64;
    });
    off.said = mv;
    if c.scope == 0 { return off; }
    if c.acc < 100 && moves.len() > 1 {
        // Wrong at a fixed set of positions: another legal move, by key.
        let h = key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
        if h % 100 >= c.acc {
            if let Some(m) = mv {
                let i = moves.iter().position(|&x| x == m).unwrap();
                mv = Some(moves[(i + 1 + (h / 100) as usize % (moves.len() - 1)) % moves.len()]);
            }
        }
    }
    off.said = mv;
    if mv == tt_move { return off; }
    if c.flags & 1 != 0 && tt_move.is_some() { return off; }
    if c.flags & 2 != 0 { return Oracle { first: None, no_singular: mv.is_some(), after_tt: false, said: mv }; }
    Oracle { first: mv, no_singular: false, after_tt: c.flags & 8 != 0, said: mv }
}

/// The best move of a separate, deeper search of this node.
fn searched(board: &Board, key: u64, depth: i32, rep: &[u64]) -> Option<Move> {
    if let Some(m) = STATE.with(|s| s.borrow().cache.get(&key).filter(|e| e.0 >= depth).map(|e| e.1)) {
        return Some(m);
    }
    let mut e = STATE.with(|s| s.borrow_mut().engine.take()).expect("oracle engine");
    INSIDE.with(|i| i.set(true));
    let mut b = board.clone();
    let (mv, nodes) = crate::search::oracle_search(&mut b, &mut e, depth, key, rep);
    INSIDE.with(|i| i.set(false));
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.engine = Some(e);
        s.st.oracle_nodes += nodes;
        if let Some(m) = mv { s.cache.insert(key, (depth, m)); }
    });
    mv
}

/// A PV node or root iteration ended with a proven best move.
pub(crate) fn finished(depth: i32, root: bool, had_tt: bool, first: bool, best: Option<Move>, said: Option<Move>) {
    if INSIDE.with(|i| i.get()) || !STATS_ON.with(|s| s.get()) { return; }
    STATE.with(|s| {
        let st = &mut s.borrow_mut().st;
        if root {
            st.root += 1;
            st.root_first += first as u64;
            return;
        }
        let b = bucket(depth);
        if said.is_some() {
            // [no TT move][nodes, first right, prior right, prior right where first is wrong]
            let a = &mut st.agree[!had_tt as usize];
            let p = said == best;
            for (x, y) in a.iter_mut().zip([true, first, p, p && !first]) { *x += y as u64; }
        }
        st.pv[b] += 1;
        st.pv_first[b] += first as u64;
        if !had_tt {
            st.pv_nott[b] += 1;
            st.pv_nott_first[b] += first as u64;
        }
    });
}

/// The policy net's top move and its probability in permille.
fn asked(board: &Board, key: u64, moves: &[Move]) -> Option<(i32, Move)> {
    use std::io::{BufRead, Write};
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if let Some(&e) = s.policy.get(&key) {
            return Some(e);
        }
        let (i, o) = s.pipe.get_or_insert_with(|| {
            let cmd = std::env::var("PP_SRV").expect("PP_SRV");
            let mut c = std::process::Command::new("sh").args(["-c", &cmd])
                .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().expect("policy server");
            (c.stdin.take().unwrap(), std::io::BufReader::new(c.stdout.take().unwrap()))
        });
        writeln!(i, "{}", crate::tune::board_to_fen(board)).unwrap();
        let mut l = String::new();
        o.read_line(&mut l).unwrap();
        let (u, p) = l.split_whitespace().next().expect("policy answer").split_once(':').unwrap();
        let m = moves.iter().copied().find(|&m| move_to_uci(m) == u).unwrap_or_else(|| panic!("policy move {u} is not legal"));
        let e = (p.parse().unwrap(), m);
        s.policy.insert(key, e);
        Some(e)
    })
}

fn fresh_oracle() {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.cache.clear();
        match s.engine.as_mut() {
            Some(e) => e.clear_for_new_game(),
            None => {
                let mut e = Box::new(EngineState::new());
                e.set_hash(32);
                s.engine = Some(e);
            }
        }
    });
}

/// `PP_ARM=<arm>`: run an arm inside `bench` (the control must be bench-identical).
pub(crate) fn from_env() {
    if let Ok(a) = std::env::var("PP_ARM") {
        CFG.with(|c| c.set(parse(&a)));
        fresh_oracle();
    }
}

pub(crate) fn handle(cmd: &str, board: &mut Board, engine: &mut EngineState) {
    let (head, pos) = cmd.split_once('|').unwrap_or((cmd, "position startpos"));
    let pos = pos.trim().to_string();
    let t: Vec<&str> = head.split_whitespace().collect();
    let depth: i32 = t[1].parse().unwrap();
    let deep: i32 = t[2].parse().unwrap();
    crate::search::QUIET_SEARCH.with(|q| q.set(true));
    CFG.with(|c| c.set(parse("n:0")));
    STATE.with(|s| s.borrow_mut().table = None);
    if deep > 0 {
        engine.set_hash(256);
        engine.clear_for_new_game();
        handle_position(&pos, board, engine);
        crate::search::handle_go(&format!("go depth {}", deep), board, engine);
        let tt = std::mem::replace(&mut engine.tt, TransTable::new(1));
        STATE.with(|s| s.borrow_mut().table = Some(tt));
    }
    STATS_ON.with(|s| s.set(true));
    for arm in &t[3..] {
        let cfg = parse(arm);
        CFG.with(|c| c.set(cfg));
        if cfg.src == Src::Search { fresh_oracle(); }
        STATE.with(|s| s.borrow_mut().st = Stats::default());
        engine.set_hash(32);
        engine.clear_for_new_game();
        handle_position(&pos, board, engine);
        let bm = crate::search::handle_go(&format!("go depth {}", depth), board, engine).unwrap_or_default();
        let score = crate::search::LAST_SEARCH_SCORE.with(|s| s.get());
        let st = STATE.with(|s| s.borrow().st.clone());
        println!(
            "ARM {} nodes={} bm={} score={} pv={:?} pvf={:?} nott={:?} nottf={:?}{} root={} rootf={} asked={} found={} differs={} onodes={}",
            arm, engine.last_search_nodes, bm, score, st.pv, st.pv_first, st.pv_nott, st.pv_nott_first,
            format!(" agree={:?},{:?}", st.agree[0], st.agree[1]).replace("],[", ", "),
            st.root, st.root_first, st.asked, st.found, st.differs, st.oracle_nodes
        );
    }
    STATS_ON.with(|s| s.set(false));
    CFG.with(|c| c.set(parse("n:0")));
    flush_stdout();
}
