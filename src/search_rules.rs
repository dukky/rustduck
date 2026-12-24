//! What the search must get right whatever it does: mates, draws, honest table
//! bounds, stopping, nothing left behind on the board or the path, no illegal
//! or repeated move. These tests always run. A new idea should not fail them;
//! if one does and the idea is sound, the test is wrong: loosen it.
//!
//! What the search merely does today (which moves it prunes, reduces, extends,
//! ...) is described in `search_rules_today.rs`, which never fails a build.
//!
//! No test here holds a tuned number, a node count or a bench-like snapshot:
//! a re-tune alone must not break one.
//!
//! How they look inside: in test builds only, `negamax` and `quiescence` report
//! each node to this module when a test asks for it (`record`). Most tests
//! search a few positions and check every node of the recorded trees.
//!
//! `python3 scripts/diag/search_faults.py` plants errors in the search one at a
//! time and says which of them the tests catch.
//!
//! Left out on purpose, because the audits of 23 Dec 2026 call the rules
//! doubtful: the bound left by moves pruned unseen (other than futility), what
//! razoring returns, repetition across a null move, tablebase wins with the
//! fifty-move clock running, ProbCut's veto by the table, the correction update
//! at fail-lows with a capture, the scale of LMR's child-eval term, and the
//! truncated LMR table. The exchange evaluation has its own tests.

use super::*;
use std::cell::{Cell, RefCell};
use std::sync::OnceLock;

/// Today's rules, reported but never enforced.
#[path = "search_rules_today.rs"]
mod today;

// ---- The recorder ----------------------------------------------------------

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
enum Kind {
    Root,
    Main,
    Quiescence,
}

/// What a test needs of a position, without the net's state.
#[derive(Clone, PartialEq)]
struct Position {
    squares: [Option<Piece>; 64],
    side: Color,
    castling: u8,
    en_passant: Option<u8>,
    clock: u32,
    kings: [Option<u8>; 2],
}

impl Position {
    fn of(b: &Board) -> Self {
        Self {
            squares: b.squares,
            side: b.side_to_move,
            castling: b.castling,
            en_passant: b.en_passant,
            clock: b.halfmove_clock,
            kings: [b.white_king_sq, b.black_king_sq],
        }
    }

    fn board(&self) -> Board {
        let mut b = Board::new();
        b.squares = self.squares;
        b.side_to_move = self.side;
        b.castling = self.castling;
        b.en_passant = self.en_passant;
        b.halfmove_clock = self.clock;
        [b.white_king_sq, b.black_king_sq] = self.kings;
        b.bb = b.recompute_bb();
        b
    }

    fn legal(&self) -> Vec<Move> {
        let mut moves = Vec::new();
        self.board().generate_legal_moves(false, &mut moves);
        moves
    }
}

struct Node {
    kind: Kind,
    parent: Option<usize>,
    children: Vec<usize>,
    position: Position,
    in_check: bool,
    // The call.
    ply: usize,
    depth: i32,
    alpha: i32,
    beta: i32,
    key: u64,
    prev: Option<Move>,
    allow_null: bool,
    cut_node: bool,
    /// Quiescence entered from negamax at the same position.
    handoff: bool,
    // Search state on entry.
    excluded: Option<Move>,
    singular_on_path: i32,
    killers: [Option<Move>; 2],
    counter: Option<Move>,
    entry: Option<crate::tt::TTEntry>,
    /// The net's value, and the static eval the node should derive from it
    /// (both 0 in check).
    raw_eval: i32,
    static_eval: i32,
    // The result.
    score: i32,
    /// The search had been told to stop by the time the node returned.
    stopped: bool,
    left: Option<crate::tt::TTEntry>,
    killers_after: [Option<Move>; 2],
    /// Board, path, null-move mark and excluded moves are as they were found.
    restored: bool,
}

impl Node {
    /// The window searched: negamax first drops the mates that are out of reach.
    fn window(&self) -> (i32, i32) {
        if self.kind != Kind::Main {
            return (self.alpha, self.beta);
        }
        (self.alpha.max(mated(self.ply)), self.beta.min(-mated(self.ply + 1)))
    }

    fn fails_high(&self) -> bool {
        self.score >= self.window().1
    }
}

struct Before {
    board: Board,
    path: usize,
    null_idx: usize,
    excluded: [Option<Move>; MAX_PLY],
}

thread_local! {
    static RECORDING: Cell<bool> = const { Cell::new(false) };
    static INNER: Cell<bool> = const { Cell::new(false) };
    static NODES: RefCell<(Vec<Node>, Vec<usize>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

/// Whether the caller must hand its call over to `negamax` / `quiescence`
/// below, which record it and call back (that second call gets `false`).
pub(super) fn recording() -> bool {
    RECORDING.get() && !INNER.replace(false)
}

fn record(run: impl FnOnce()) -> Vec<Node> {
    NODES.with_borrow_mut(|n| *n = (Vec::new(), Vec::new()));
    RECORDING.set(true);
    run();
    RECORDING.set(false);
    NODES.with_borrow_mut(|n| std::mem::take(&mut n.0))
}

fn bare(board: &mut Board) -> Board {
    let net = board.nnue.take();
    let copy = board.clone();
    board.nnue = net;
    copy
}

fn enter(mut node: Node) -> usize {
    NODES.with_borrow_mut(|(nodes, open)| {
        let id = nodes.len();
        node.parent = open.last().copied();
        if let Some(p) = node.parent {
            nodes[p].children.push(id);
        }
        open.push(id);
        nodes.push(node);
        id
    })
}

#[allow(clippy::too_many_arguments)]
fn call(
    kind: Kind, board: &mut Board, depth: i32, (alpha, beta): (i32, i32), ply: usize, search: &Search,
    engine: &mut EngineState, path: &[u64], key: u64, prev: Option<Move>,
) -> (Node, Before) {
    let entry = engine.tt.probe(key);
    let in_check = board.is_in_check(board.side_to_move);
    let (raw_eval, static_eval) = if in_check {
        (0, 0)
    } else {
        let raw = engine.eval_cache.eval(board, key);
        let corrected = engine.corr.apply(&CorrIdx::new(board, prev), scale_static_eval(board, raw, &engine.search_params));
        (raw, tt_refine_eval(entry, corrected, ply))
    };
    let killers = search.killers.get(ply).copied().unwrap_or_default();
    let node = Node {
        kind, parent: None, children: Vec::new(), position: Position::of(board), in_check,
        ply, depth, alpha, beta, key, prev, allow_null: false, cut_node: false, handoff: false,
        excluded: search.excluded.get(ply).copied().flatten(),
        singular_on_path: search.se_ext.get(ply).copied().unwrap_or(0).into(),
        killers, counter: counter_move_for(engine, board.side_to_move, prev), entry, raw_eval, static_eval,
        score: 0, stopped: false, left: None, killers_after: killers, restored: false,
    };
    let before = Before { board: bare(board), path: path.len(), null_idx: search.null_idx, excluded: search.excluded };
    (node, before)
}

fn leave(id: usize, before: Before, board: &mut Board, search: &Search, engine: &EngineState, path: &[u64], score: i32) {
    let now = bare(board);
    NODES.with_borrow_mut(|(nodes, open)| {
        assert_eq!(open.pop(), Some(id));
        let n = &mut nodes[id];
        n.score = score;
        n.stopped = search.stop;
        n.left = engine.tt.probe(n.key);
        n.killers_after = search.killers.get(n.ply).copied().unwrap_or_default();
        n.restored = now == before.board
            && now.recompute_bb() == before.board.bb
            && path.len() == before.path
            && path.last() == Some(&n.key)
            && board_hash(&now, &engine.zobrist) == n.key
            && search.null_idx == before.null_idx
            && search.excluded == before.excluded;
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn negamax(
    board: &mut Board, depth: i32, alpha: i32, beta: i32, ply: usize, search: &mut Search, engine: &mut EngineState,
    path: &mut Vec<u64>, key: u64, prev: Option<Move>, allow_null: bool, known_in_check: Option<bool>, cut_node: bool,
) -> i32 {
    let (node, before) = call(Kind::Main, board, depth, (alpha, beta), ply, search, engine, path, key, prev);
    assert!(known_in_check.is_none_or(|c| c == node.in_check), "a caller passed the wrong in-check flag");
    let id = enter(Node { allow_null, cut_node, ..node });
    INNER.set(true);
    let score = super::negamax(
        board, depth, alpha, beta, ply, search, engine, path, key, prev, allow_null, known_in_check, cut_node,
    );
    leave(id, before, board, search, engine, path, score);
    score
}

#[allow(clippy::too_many_arguments)]
pub(super) fn quiescence(
    board: &mut Board, alpha: i32, beta: i32, search: &mut Search, engine: &mut EngineState, path: &mut Vec<u64>,
    key: u64, ply: usize, handoff: Option<AfterNegamax>, prev: Option<Move>,
) -> i32 {
    let (node, before) = call(Kind::Quiescence, board, 0, (alpha, beta), ply, search, engine, path, key, prev);
    let id = enter(Node { handoff: handoff.is_some(), ..node });
    INNER.set(true);
    let score = super::quiescence(board, alpha, beta, search, engine, path, key, ply, handoff, prev);
    leave(id, before, board, search, engine, path, score);
    score
}

// ---- Tools -----------------------------------------------------------------

fn big_stack<T: Send>(run: impl FnOnce() -> T + Send) -> T {
    thread::scope(|s| {
        let quiet = || {
            QUIET_SEARCH.set(true);
            run()
        };
        thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, quiet).unwrap().join().unwrap()
    })
}

/// A position with an engine of its own, to call the search at any ply.
struct Rig {
    board: Board,
    engine: Box<EngineState>,
    search: Search,
    path: Vec<u64>,
    prev: Option<Move>,
}

impl Rig {
    fn new(fen: &str) -> Self {
        let mut engine = Box::new(EngineState::new());
        engine.set_hash(1);
        let mut rig = Self { board: Board::new(), engine, search: Search::new(None), path: Vec::new(), prev: None };
        rig.set(fen);
        rig
    }

    /// Another position, everything learnt forgotten.
    fn set(&mut self, fen: &str) {
        self.engine.clear_for_new_game();
        self.search = Search::new(None);
        self.board.set_fen(fen);
        self.board.attach_nnue(self.engine.active_net());
        self.path = vec![board_hash(&self.board, &self.engine.zobrist)];
        self.prev = None;
    }

    fn play(&mut self, moves: &[&str]) {
        for m in moves {
            let mv = parse_uci_move(&mut self.board, m).unwrap_or_else(|| panic!("{m} is illegal"));
            self.make(mv);
        }
    }

    fn make(&mut self, mv: Move) {
        self.board.make_move(mv);
        self.path.push(board_hash(&self.board, &self.engine.zobrist));
        self.prev = Some(mv);
    }

    fn key(&self) -> u64 {
        *self.path.last().unwrap()
    }

    fn legal(&mut self) -> Vec<Move> {
        let mut moves = Vec::new();
        self.board.generate_legal_moves(false, &mut moves);
        moves
    }

    fn negamax_as(&mut self, depth: i32, alpha: i32, beta: i32, ply: usize, cut_node: bool) -> i32 {
        let key = self.key();
        super::negamax(
            &mut self.board, depth, alpha, beta, ply, &mut self.search, &mut self.engine, &mut self.path, key,
            self.prev, true, None, cut_node,
        )
    }

    fn negamax(&mut self, depth: i32, alpha: i32, beta: i32, ply: usize) -> i32 {
        self.negamax_as(depth, alpha, beta, ply, false)
    }

    fn quiescence(&mut self, alpha: i32, beta: i32, ply: usize) -> i32 {
        let key = self.key();
        super::quiescence(
            &mut self.board, alpha, beta, &mut self.search, &mut self.engine, &mut self.path, key, ply, None, self.prev,
        )
    }

    /// Put an entry for the position into the table, its score as seen at `ply`.
    fn store(&mut self, depth: i32, score: i32, ply: usize, bound: Bound, best: Option<Move>, pv: bool) {
        let key = self.key();
        self.engine.tt.clear();
        self.engine.tt.store(key, depth, score_to_tt(score, ply), None, bound, best, pv);
    }

    fn static_eval(&mut self) -> i32 {
        let key = self.key();
        let raw = self.engine.eval_cache.eval(&self.board, key);
        scale_static_eval(&self.board, raw, &self.engine.search_params)
    }

    /// One root search, recorded as a node of its own above its moves.
    fn root(&mut self, depth: i32, alpha: i32, beta: i32, moves: &mut Vec<Move>) -> (i32, Option<Move>, bool) {
        let key = self.key();
        let Rig { board, engine, search, path, .. } = self;
        let id = RECORDING.get().then(|| {
            let (node, before) = call(Kind::Root, board, depth, (alpha, beta), 0, search, engine, path, key, None);
            (enter(node), before)
        });
        let result = search_root(board, depth, alpha, beta, key, search, engine, moves, path);
        if let Some((id, before)) = id {
            leave(id, before, board, search, engine, path, result.0);
        }
        result
    }

    /// Iterative deepening, with a window round the last score that is opened
    /// when the score falls outside it.
    fn deepen(&mut self, depth: i32) {
        let mut moves = self.legal();
        let mut last = 0;
        for d in 1..=depth {
            let (mut score, _, mut finished) = self.root(d, last - 20, last + 20, &mut moves);
            if finished && (score - last).abs() >= 20 {
                (score, _, finished) = self.root(d, -INF, INF, &mut moves);
            }
            if !finished {
                return;
            }
            last = score;
        }
    }
}

const MATE_NEAR: i32 = MATE_SCORE - 1000;

fn mated(ply: usize) -> i32 {
    -MATE_SCORE + ply as i32
}

struct Tree {
    name: String,
    nodes: Vec<Node>,
}

/// A move tried at a node, with its searches in order (reduced, full, ...).
struct Tried {
    mv: Move,
    searches: Vec<usize>,
}

/// A node's children by the reason they were searched.
#[derive(Default)]
struct Parts {
    null: Option<usize>,
    /// ProbCut: the quiescence search and, if that beat the bound, the deeper one.
    probcut: Vec<(usize, Option<usize>)>,
    /// Same position, table move left out (singular test).
    verification: Option<usize>,
    /// Same position handed to quiescence.
    handoff: Option<usize>,
    tried: Vec<Tried>,
}

impl Tree {
    fn parts(&self, id: usize) -> Parts {
        let n = &self.nodes[id];
        let mut p = Parts::default();
        let mut probing = false;
        for &c in &n.children {
            let child = &self.nodes[c];
            if child.ply == n.ply && n.kind != Kind::Root {
                match child.kind {
                    Kind::Quiescence => p.handoff = Some(c),
                    _ => p.verification = Some(c),
                }
                continue;
            }
            let Some(mv) = child.prev else {
                p.null = Some(c);
                continue;
            };
            if n.kind == Kind::Main && child.kind == Kind::Quiescence {
                p.probcut.push((c, None));
                probing = child.score <= child.alpha;
            } else if probing {
                p.probcut.last_mut().unwrap().1 = Some(c);
                probing = false;
            } else {
                match p.tried.last_mut() {
                    Some(t) if t.mv == mv => t.searches.push(c),
                    _ => p.tried.push(Tried { mv, searches: vec![c] }),
                }
            }
        }
        p
    }

    /// The depth the node's moves were searched with (its own, after the check
    /// extension and the reduction without a table move).
    fn move_depth(&self, id: usize, p: &Parts) -> i32 {
        let n = &self.nodes[id];
        let first = &p.tried[0];
        if n.kind == Kind::Main && n.entry.and_then(|e| e.best) == Some(first.mv) {
            return n.depth + n.in_check as i32;
        }
        self.nodes[first.searches[0]].depth + 1
    }

    fn at(&self, id: usize) -> String {
        let mut line = Vec::new();
        let mut i = Some(id);
        while let Some(x) = i {
            let n = &self.nodes[x];
            line.push(format!("{}{}", n.prev.map_or("--".into(), move_to_uci), if n.excluded.is_some() { "*" } else { "" }));
            i = n.parent;
        }
        line.reverse();
        let n = &self.nodes[id];
        format!("{:?} depth {} window ({}, {}) score {} in {} after {}", n.kind, n.depth, n.alpha, n.beta, n.score, self.name, line.join(" "))
    }
}

/// Middlegames, endgames, checks, promotions, near mates and near draws.
const POSITIONS: [(&str, i32); 12] = [
    ("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", 8),
    ("r1bq1rk1/pppn1ppp/3bpn2/3p4/2PP4/2N1PN2/PPQ2PPP/R1B1KB1R w KQ - 2 8", 9),
    ("8/2p5/3p4/KP5r/1R3pk1/4P1p1/5P2/8 w - - 0 1", 11),
    ("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", 8),
    ("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", 8),
    ("4rrk1/pp1n3p/3q2pQ/2p1pb2/2PP4/2P3N1/P2B2PP/4RRK1 b - - 7 19", 8),
    ("r3r1k1/2p2ppp/p1p1bn2/8/1q2P3/2NPQN2/PPP3PP/R4RK1 b - - 2 15", 9),
    ("6k1/6p1/6Pp/ppp5/3pn2P/1P3K2/1PP2P2/8 b - - 0 1", 11),
    ("8/P6k/8/8/8/6q1/1p4PP/R6K w - - 0 1", 9),
    ("6k1/5ppp/8/8/8/1q6/r4PPP/3R2K1 w - - 90 80", 9),
    ("3r2k1/5ppp/8/8/7q/6P1/5P1P/3Q2K1 b - - 0 1", 8),
    ("8/8/4k3/8/2R5/8/3K1r2/8 b - - 94 90", 9),
];

fn grow(setup: impl Fn(&mut Rig)) -> Vec<Tree> {
    let mut rig = Rig::new(POSITIONS[0].0);
    POSITIONS
        .iter()
        .map(|&(fen, depth)| {
            rig.set(fen);
            setup(&mut rig);
            Tree { name: fen.to_string(), nodes: record(|| rig.deepen(depth)) }
        })
        .collect()
}

/// The recorded trees most tests read (searched once).
fn trees() -> &'static [Tree] {
    static TREES: OnceLock<Vec<Tree>> = OnceLock::new();
    TREES.get_or_init(|| big_stack(|| grow(|_| {})))
}

/// Runs `check` on every node searched to its end; it returns whether the node
/// was a case of the rule.
#[track_caller]
fn every_node_of(trees: &[Tree], mut check: impl FnMut(&Tree, usize, &Node) -> bool) {
    let mut cases = 0;
    for t in trees {
        for (id, n) in t.nodes.iter().enumerate() {
            cases += (!n.stopped && check(t, id, n)) as usize;
        }
    }
    assert!(cases > 0, "the trees hold no case of this rule");
}

/// `every_node` for a rule that a search may do without: no case is fine.
fn any_node(mut check: impl FnMut(&Tree, usize, &Node) -> bool) {
    every_node(|t, id, n| {
        check(t, id, n);
        true
    });
}

#[track_caller]
fn every_node(check: impl FnMut(&Tree, usize, &Node) -> bool) {
    every_node_of(trees(), check);
}

fn null_window(n: &Node) -> bool {
    n.beta - n.alpha == 1
}

// ---- Transposition table ---------------------------------------------------

/// A score no search of the position would return by itself.
const TOLD: i32 = 4321;
const QUIET: &str = "r1bq1rk1/pppn1ppp/3bpn2/3p4/2PP4/2N1PN2/PPQ2PPP/R1B1KB1R w KQ - 2 8";

#[test]
fn a_bound_that_says_nothing_about_the_window_does_not_cut() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let best = rig.legal()[0];
        for (bound, window) in [(Bound::Lower, TOLD + 1), (Bound::Upper, TOLD)] {
            rig.search = Search::new(None);
            rig.store(3, TOLD, 2, bound, Some(best), false);
            rig.negamax(3, window - 1, window, 2);
            assert!(rig.search.nodes > 1, "negamax cut with beta {window}");
        }
        rig.store(0, TOLD, 2, Bound::Upper, None, false);
        assert_ne!(rig.quiescence(TOLD - 1, TOLD, 2), TOLD);
    });
}

#[test]
fn a_much_shallower_search_does_not_answer_for_a_deep_one() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let best = rig.legal()[0];
        rig.store(1, TOLD, 2, Bound::Upper, Some(best), false);
        rig.negamax(6, TOLD, TOLD + 1, 2);
        assert!(rig.search.nodes > 1);
    });
}

#[test]
fn a_stored_move_is_a_legal_move() {
    every_node(|t, id, n| {
        let Some(best) = n.left.and_then(|e| e.best) else { return false };
        assert!(n.position.legal().contains(&best), "{}", t.at(id));
        true
    });
}

#[test]
fn a_stored_bound_says_truthfully_what_the_node_found() {
    every_node(|t, id, n| {
        let Some(e) = n.left.filter(|e| !same_entry(n.entry, Some(*e))) else { return false };
        // A draw by repetition belongs to the path, not to the position.
        if n.score == 0 || n.excluded.is_some() || t.nodes[id].children.iter().any(|&c| t.nodes[c].ply == n.ply && t.nodes[c].score == 0) {
            return false;
        }
        assert_eq!(score_from_tt(e.score, n.ply), n.score, "{}", t.at(id));
        let (alpha, beta) = n.window();
        let honest = match e.bound {
            Bound::Lower => n.score >= beta,
            Bound::Upper => n.score <= alpha,
            Bound::Exact => alpha < n.score && n.score < beta,
        };
        assert!(honest, "{}", t.at(id));
        true
    });
}

fn same_entry(a: Option<crate::tt::TTEntry>, b: Option<crate::tt::TTEntry>) -> bool {
    let fields = |e: crate::tt::TTEntry| (e.depth, e.score, e.static_eval, e.bound == Bound::Exact, e.bound == Bound::Lower, e.best, e.pv);
    a.map(fields) == b.map(fields)
}

#[test]
fn a_stored_entry_never_claims_more_depth_than_was_searched() {
    every_node(|t, id, n| {
        let Some(e) = n.left.filter(|e| !same_entry(n.entry, Some(*e))) else { return false };
        let own = n.depth + (n.kind != Kind::Root && n.in_check) as i32;
        assert!(e.depth as i32 <= own.max(0), "entry depth {}: {}", e.depth, t.at(id));
        true
    });
}

/// Neither the correction, the fifty-move scaling nor a table bound may get
/// into the table, or they would be applied again at every load.
#[test]
fn the_table_holds_the_uncorrected_eval() {
    every_node(|t, id, n| {
        let Some(eval) = n.left.and_then(|e| e.static_eval()).filter(|_| !same_entry(n.entry, n.left)) else { return false };
        assert!(!n.in_check, "{}", t.at(id));
        assert_eq!(eval, n.raw_eval, "{}", t.at(id));
        n.static_eval != n.raw_eval
    });
}

#[test]
fn a_bound_moves_the_static_eval_only_in_the_direction_it_proves() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let mut refined = |bound, score, eval| {
            rig.store(5, score, 3, bound, None, false);
            tt_refine_eval(rig.engine.tt.probe(rig.path[0]), eval, 3)
        };
        assert_eq!([refined(Bound::Lower, 100, 40), refined(Bound::Lower, 100, 140)], [100, 140]);
        assert_eq!([refined(Bound::Upper, 100, 40), refined(Bound::Upper, 100, 140)], [40, 100]);
        assert_eq!([refined(Bound::Exact, 100, 40), refined(Bound::Exact, 100, 140)], [100, 100]);
        for mate in [mated(9), -mated(9)] {
            assert_eq!(refined(Bound::Exact, mate, 40), 40, "a mate is no evaluation");
        }
    });
}

#[test]
fn a_stored_mate_keeps_its_distance_from_the_position() {
    big_stack(|| {
        // Black is mated next move whatever it does; then the same as a mate for White.
        for fen in ["k6n/8/8/8/8/8/1R6/2R4K b - - 0 1", "7k/8/5K2/8/8/8/8/R7 w - - 0 1"] {
            let mut rig = Rig::new(fen);
            let near = rig.negamax(6, -INF, INF, 1);
            assert!(near.abs() > MATE_NEAR, "{fen}: {near}");
            // The stored score answers for another ply.
            let bound = if near > 0 { near - 7 } else { near + 7 };
            let nodes = rig.search.nodes;
            assert_eq!(rig.negamax(1, bound, bound + 1, 5), near - 4 * near.signum(), "{fen}");
            assert_eq!(rig.search.nodes, nodes + 1, "{fen}: not from the table");
        }
    });
}

#[test]
fn a_search_of_some_root_moves_leaves_no_bound_for_the_position() {
    big_stack(|| {
        for threads in [1, 3] {
            let mut rig = Rig::new(QUIET);
            rig.engine.set_threads(threads);
            let reply = handle_go("go depth 5 searchmoves a2a3 h2h4", &mut rig.board, &mut rig.engine);
            assert!(["a2a3", "h2h4"].contains(&reply.as_deref().unwrap()));
            assert!(rig.engine.tt.probe(rig.key()).is_none(), "{threads} threads");
        }
    });
}

// ---- Mate distance ---------------------------------------------------------

/// Whether the side to move mates in at most `plies`, by trying everything.
fn mates_within(board: &mut Board, plies: usize) -> bool {
    let mut moves = Vec::new();
    board.generate_legal_moves(false, &mut moves);
    moves.into_iter().any(|mv| {
        let undo = board.make_move(mv);
        let mut replies = Vec::new();
        board.generate_legal_moves(false, &mut replies);
        let wins = if replies.is_empty() {
            board.is_in_check(board.side_to_move)
        } else {
            plies >= 3
                && replies.into_iter().all(|r| {
                    let undo = board.make_move(r);
                    let wins = mates_within(board, plies - 2);
                    board.undo_move(r, undo);
                    wins
                })
        };
        board.undo_move(mv, undo);
        wins
    })
}

#[test]
fn a_forced_mate_is_reported_at_its_shortest_length() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        for fen in [
            "6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1",
            "7k/8/5K2/8/8/8/8/R7 w - - 0 1",
            "k7/8/3K4/8/8/8/8/7Q w - - 0 1",
            "7r/8/8/8/8/3k4/8/3K4 b - - 0 1",
            "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4",
        ] {
            rig.set(fen);
            let mut board = bare(&mut rig.board);
            let plies = (1..=5).step_by(2).find(|&n| mates_within(&mut board, n)).expect(fen);
            // Twice: the second search starts from the first one's table.
            for run in ["cold", "warm"] {
                handle_go("go depth 10", &mut rig.board, &mut rig.engine);
                assert_eq!(LAST_SEARCH_SCORE.get(), -mated(plies), "{run}: {fen}");
            }
        }
    });
}

#[test]
fn no_score_is_better_than_a_mate_from_this_ply() {
    every_node(|t, id, n| {
        // A window of nothing but closer mates is answered with its own bound.
        let answered = n.children.is_empty() && n.score == n.alpha;
        assert!(answered || (mated(n.ply) <= n.score && n.score <= -mated(n.ply + 1)), "{}", t.at(id));
        n.score.abs() > MATE_NEAR
    });
}

#[test]
fn only_a_side_in_check_without_a_legal_move_is_mated_on_the_spot() {
    every_node(|t, id, n| {
        // A window of nothing but closer mates is answered with its own bound.
        let (alpha, beta) = n.window();
        if !n.children.is_empty() || n.score != mated(n.ply) || alpha >= beta {
            return false;
        }
        assert!(n.in_check && n.position.legal().is_empty(), "{}", t.at(id));
        true
    });
}

#[test]
fn a_node_that_reports_being_mated_has_tried_every_move() {
    let check = |t: &Tree, id: usize, n: &Node| {
        let p = t.parts(id);
        if n.kind != Kind::Main || n.score > -MATE_NEAR || n.fails_high() || p.tried.is_empty() {
            return false;
        }
        assert_eq!(p.tried.len() + n.excluded.is_some() as usize, n.position.legal().len(), "{}", t.at(id));
        true
    };
    // Mate in two by a quiet move, against which Black has many quiets.
    let near_mates = big_stack(|| {
        let mut rig = Rig::new(QUIET);
        ["k6n/4pppp/8/8/8/8/2R5/3R3K w - - 0 1", "k3r2n/4pppp/8/8/8/6P1/2R2P2/3R2K1 w - - 0 1"]
            .map(|fen| {
                rig.set(fen);
                Tree { name: fen.into(), nodes: record(|| rig.deepen(9)) }
            })
    });
    every_node_of(&near_mates, check);
    every_node(|t, id, n| check(t, id, n) || n.kind == Kind::Main);
}

// ---- Draws -----------------------------------------------------------------

#[test]
fn a_position_met_before_is_a_draw() {
    big_stack(|| {
        // In the game, then in the search. Black is a queen down throughout.
        let mut rig = Rig::new("6k1/5ppp/8/8/8/8/5PPP/3Q2K1 w - - 0 1");
        rig.play(&["d1d2", "g8f8", "d2d1", "f8g8"]);
        assert_eq!(rig.negamax(3, -INF, INF, 1), 0);
        assert_eq!(rig.quiescence(-INF, INF, 1), 0);
        rig.play(&["h2h3", "g8f8"]);
        assert_ne!(rig.negamax(1, -INF, INF, 1), 0, "a pawn move ends all repetitions");
    });
    // In the tree: found by comparing positions, not keys.
    every_node(|t, id, n| {
        if n.kind == Kind::Root || n.ply < 4 || n.handoff || n.excluded.is_some() {
            return false;
        }
        let (mut i, mut back) = (id, 0);
        while let Some(p) = t.nodes[i].parent {
            // Not across a null move; a verification search is the same position.
            if t.nodes[i].prev.is_none() {
                return false;
            }
            if t.nodes[p].ply != t.nodes[i].ply {
                back += 1;
            }
            i = p;
            let past = &t.nodes[p].position;
            if back >= 4 && back <= n.position.clock && (Position { clock: n.position.clock, ..past.clone() }) == n.position {
                assert!(n.score == 0 || n.score == mated(n.ply), "{}", t.at(id));
                return true;
            }
        }
        false
    });
}

#[test]
fn a_side_that_can_repeat_never_scores_below_a_draw() {
    big_stack(|| {
        // Black is lost, but its knight can go back into the first position.
        let fen = "1n4k1/5ppp/8/8/8/8/5PPP/3Q2K1 w - - 0 1";
        let mut rig = Rig::new(fen);
        let prepare = |rig: &mut Rig| {
            rig.set(fen);
            rig.play(&["d1d2", "b8c6", "d2d1"]);
        };
        prepare(&mut rig);
        assert!(rig.static_eval() < -200);
        for depth in 0..6 {
            prepare(&mut rig);
            assert_eq!(rig.negamax(depth, -500, 500, 3), 0, "depth {depth}");
            // The draw belongs to this path: the table must not learn it.
            let entry = rig.engine.tt.probe(rig.key());
            assert!(entry.is_none_or(|e| e.bound == Bound::Upper), "depth {depth}");
            prepare(&mut rig);
            assert_eq!(rig.negamax(depth, -500, -499, 3), 0, "depth {depth}");
        }
        prepare(&mut rig);
        assert_eq!(rig.quiescence(-500, 500, 3), 0);
        // Not with the move that is left out, nor back across a null move.
        prepare(&mut rig);
        rig.search.excluded[3] = parse_uci_move(&mut rig.board, "c6b8");
        let score = rig.negamax(3, -500, 500, 3);
        assert!(score < 0, "{score}");
        prepare(&mut rig);
        let key = rig.key();
        assert!(upcoming_repetition(&rig.board, &rig.path, key, &rig.search, 3));
        rig.search.null_idx = 1;
        assert!(!upcoming_repetition(&rig.board, &rig.path, key, &rig.search, 3));
    });
}

#[test]
fn the_hundredth_quiet_halfmove_draws_unless_it_mates() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        for (fen, expected) in [
            ("6k1/5ppp/8/8/8/8/5PPP/3Q2K1 b - - 100 80", 0),
            ("3Q2k1/5ppp/8/8/8/8/5PPP/6K1 b - - 100 80", mated(3)),
        ] {
            rig.set(fen);
            assert_eq!(rig.negamax(4, -INF, INF, 3), expected);
            assert_eq!(rig.quiescence(-INF, INF, 3), expected);
        }
        // One halfmove before, only a capture, a pawn move or a mate still counts.
        rig.set("6k1/5ppp/8/8/8/8/5PPP/Q5K1 w - - 99 80");
        assert_eq!(rig.negamax(3, -INF, INF, 2), -mated(3));
        rig.set("6k1/5pp1/7p/8/8/8/8/Q5K1 w - - 99 80");
        assert_eq!(rig.negamax(1, -INF, INF, 2), 0, "nothing resets the clock");
        rig.set("6k1/5pp1/7p/8/8/8/7P/Q5K1 w - - 99 80");
        assert!(rig.negamax(4, -INF, INF, 2) > 200, "a pawn move does");
    });
}

#[test]
fn material_that_cannot_win_is_a_draw() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        for (fen, dead) in [
            ("8/8/4k3/8/8/2NK4/8/8 w - - 0 1", true),
            ("8/8/4k3/8/8/2BK4/8/8 b - - 0 1", true),
            ("8/8/4k3/8/8/2RK4/8/8 w - - 0 1", false),
            ("8/8/4k3/8/8/2NK4/7P/8 w - - 0 1", false),
        ] {
            rig.set(fen);
            assert_eq!(rig.negamax(2, -INF, INF, 2) == 0, dead, "{fen}");
            assert_eq!(rig.quiescence(-INF, INF, 2) == 0, dead, "{fen}");
        }
    });
}

#[test]
fn no_legal_move_is_mate_in_check_and_a_draw_otherwise() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        for (fen, expected) in [("k7/2Q5/2K5/8/8/8/8/8 b - - 0 1", 0), ("k7/1Q6/2K5/8/8/8/8/8 b - - 0 1", mated(7))] {
            rig.set(fen);
            for depth in 0..5 {
                assert_eq!(rig.negamax(depth, -INF, INF, 7), expected, "depth {depth}: {fen}");
            }
        }
    });
}

// ---- Null move -------------------------------------------------------------

#[test]
fn a_null_move_only_passes_the_turn() {
    any_node(|t, id, n| {
        let Some(null) = (n.kind == Kind::Main).then(|| t.parts(id).null).flatten().map(|c| &t.nodes[c]) else { return false };
        let (now, then) = (&n.position, &null.position);
        assert!(now.squares == then.squares && now.castling == then.castling && now.side != then.side, "{}", t.at(id));
        assert!(then.en_passant.is_none() && then.clock > now.clock, "{}", t.at(id));
        true
    });
}

/// The opponent wasted no move in a real game, so the mate is not proven.
#[test]
fn a_mate_found_after_passing_is_not_reported_as_a_mate() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        // Just enough above beta to pass, too deep to stop on the static eval.
        let beta = rig.static_eval() - crate::tunables::nmp_eval_margin();
        let depth = RFP_MAX_DEPTH + 2;
        // The table says that the opponent, to move, is mated.
        let passed = crate::tt::null_move_hash(rig.key(), rig.board.en_passant, &rig.engine.zobrist);
        rig.engine.tt.store(passed, depth, score_to_tt(mated(8), 2), None, Bound::Upper, None, false);
        assert!(rig.negamax_as(depth, beta - 1, beta, 1, true) < MATE_NEAR);
    });
}

#[test]
fn every_node_leaves_board_path_and_marks_as_it_found_them() {
    every_node(|t, id, n| {
        assert!(n.restored, "{}", t.at(id));
        true
    });
    // Also when the search is stopped in the middle.
    for t in stopped_trees() {
        for (id, n) in t.nodes.iter().enumerate() {
            assert!(n.restored, "stopped: {}", t.at(id));
        }
    }
}

// ---- Pruning, reductions, extensions ---------------------------------------

/// Checked with limits of 0, which the UCI options allow.
#[test]
fn a_node_with_a_legal_move_always_searches_one() {
    let trees = big_stack(|| {
        grow(|rig| {
            let p = &mut rig.engine.search_params;
            [p.lmp_limit_d1, p.lmp_limit_d2, p.lmp_limit_d3] = [0; 3];
        })
    });
    every_node_of(&trees, |t, id, n| {
        assert!(n.score.abs() <= MATE_SCORE, "{}", t.at(id));
        n.kind == Kind::Main
    });
}

#[test]
fn a_node_reports_its_best_move_s_score() {
    every_node(|t, id, n| {
        let p = t.parts(id);
        if p.tried.is_empty() {
            return false;
        }
        let best = p.tried.iter().map(|m| -t.nodes[*m.searches.last().unwrap()].score).max().unwrap();
        // Inside the window the score is exact; only a draw may be in hand.
        let (alpha, beta) = n.window();
        if n.kind != Kind::Main || n.score <= alpha || n.score >= beta || n.score == 0 {
            return false;
        }
        assert_eq!(n.score, best, "{}", t.at(id));
        true
    });
}

#[test]
fn a_singular_test_leaves_its_move_out_and_stores_nothing() {
    any_node(|t, id, n| {
        let Some(left_out) = n.excluded else { return false };
        let p = t.parts(id);
        assert!(p.tried.iter().all(|m| m.mv != left_out), "{}", t.at(id));
        // The slot may be lost to another position, never rewritten.
        assert!(n.left.is_none() || same_entry(n.left, n.entry), "{}", t.at(id));
        true
    });
}

#[test]
fn quiescence_never_stands_pat_when_mated_and_may_decline_captures_otherwise() {
    big_stack(|| {
        let mut rig = Rig::new("6k1/8/8/8/8/8/r7/1r4K1 w - - 0 1");
        assert_eq!(rig.quiescence(-INF, INF, 2), mated(2));
        for (fen, _) in POSITIONS {
            rig.set(fen);
            if !rig.board.is_in_check(rig.board.side_to_move) {
                let eval = rig.static_eval();
                assert!(rig.quiescence(-INF, INF, 2) >= eval, "{fen}");
            }
        }
    });
}

/// Stand pat or a draw in hand may narrow the window, nothing may widen it.
#[test]
fn a_quiescence_child_gets_no_wider_a_window_than_its_parent_has() {
    every_node(|t, id, n| {
        if n.kind != Kind::Quiescence {
            return false;
        }
        for child in n.children.iter().map(|&c| &t.nodes[c]) {
            assert!(child.alpha >= -n.beta && child.beta <= -n.alpha, "({}, {}) below {}", child.alpha, child.beta, t.at(id));
            assert!(child.alpha < child.beta, "{}", t.at(id));
        }
        !n.children.is_empty()
    });
}

// ---- Move picker -----------------------------------------------------------

#[test]
fn every_move_tried_is_legal_and_tried_once() {
    every_node(|t, id, n| {
        let p = t.parts(id);
        let legal = n.position.legal();
        for (i, m) in p.tried.iter().enumerate() {
            assert!(legal.contains(&m.mv), "{} at {}", move_to_uci(m.mv), t.at(id));
            assert!(p.tried[..i].iter().all(|o| o.mv != m.mv), "{} twice at {}", move_to_uci(m.mv), t.at(id));
        }
        !p.tried.is_empty()
    });
}

/// Two positions can share a key, so the stored move may not fit this one.
#[test]
fn an_illegal_table_move_is_never_played() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        for foreign in [Move::new(36, 28, None, false, false), Move::new(0, 56, None, false, false), Move::new(4, 6, None, false, true)] {
            rig.set(QUIET);
            assert!(!rig.legal().contains(&foreign));
            let t = Tree {
                name: "a foreign table move".into(),
                nodes: record(|| {
                    rig.store(0, 0, 2, Bound::Upper, Some(foreign), false);
                    rig.negamax(3, -INF, INF, 2);
                }),
            };
            let tried = t.parts(0).tried;
            let legal = rig.legal();
            assert!(!tried.is_empty() && tried.iter().all(|m| legal.contains(&m.mv)));
        }
    });
}

// ---- What the search learns ------------------------------------------------

/// Signs and sides only: how much is learnt, and by which moves, is free.
#[test]
fn a_cutoff_never_rewards_a_failed_move_or_blames_its_own() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let (mut quiets, mut captures) = (0, 0);
        for (fen, _) in POSITIONS {
            rig.set(fen);
            for first in rig.legal() {
                let start = |rig: &mut Rig| {
                    rig.set(fen);
                    rig.make(first);
                };
                start(&mut rig);
                if rig.board.is_in_check(rig.board.side_to_move) {
                    continue;
                }
                // One ply deep, so that no other node of this side learns.
                let best = rig.negamax(1, -INF, INF, 3);
                start(&mut rig);
                let nodes = record(|| {
                    rig.negamax(1, best - 200, best, 3);
                });
                let t = Tree { name: fen.into(), nodes };
                let mut failed: Vec<Move> = t.parts(0).tried.iter().map(|m| m.mv).collect();
                let (board, engine) = (&rig.board, &rig.engine);
                let side = board.side_to_move;
                // A reply is remembered for the side that made it.
                assert!(counter_move_for(engine, side.opposite(), Some(first)).is_none(), "{} in {fen}", move_to_uci(first));
                let Some(cutter) = failed.pop().filter(|_| t.nodes[0].score >= best) else { continue };
                let maps = node_threat_maps(board, &engine.search_params);
                let threats = history_threats(&maps, &engine.search_params);
                let learnt = |mv: Move| {
                    if is_capture_move(board, mv) {
                        (capture_history_score(engine, side, board, mv), 0)
                    } else {
                        (history_score(&engine.history, side, threats, mv), continuation_history_score(engine, board, Some(first), mv))
                    }
                };
                // Two pieces of a kind that go to the same square share a slot.
                let slot = |mv: Move| (mover_kind(board, mv), mv.to());
                let what = |mv: Move| format!("{} after the cutoff by {} in {fen}", move_to_uci(mv), move_to_uci(cutter));
                for &mv in failed.iter().filter(|&&mv| slot(mv) != slot(cutter)) {
                    let (a, b) = learnt(mv);
                    assert!(a <= 0 && b <= 0, "rewarded: {}", what(mv));
                    *(if is_capture_move(board, mv) { &mut captures } else { &mut quiets }) += 1;
                }
                if failed.iter().all(|&mv| slot(mv) != slot(cutter)) {
                    let (a, b) = learnt(cutter);
                    assert!(a >= 0 && b >= 0, "blamed: {}", what(cutter));
                }
            }
        }
        assert!(quiets > 0 && captures > 0);
    });
}

#[test]
fn history_stays_bounded_and_follows_the_last_results() {
    let mut h = 0i16;
    for sign in [1, -1] {
        for depth in (1..60).cycle().take(5000) {
            let before = h;
            apply_gravity(&mut h, sign * history_bonus(depth));
            assert!((h as i32).abs() <= HISTORY_MAX);
            assert!((h as i32 - before as i32) * sign >= 0);
        }
        assert!(h as i32 * sign > HISTORY_MAX / 2);
    }
    assert!((1..60).all(|d| history_bonus(d) > 0 && history_bonus(d) >= history_bonus(d - 1)));
}

#[test]
fn the_correction_moves_the_eval_towards_an_exact_result_and_ignores_mates() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let idx = CorrIdx::new(&rig.board, None);
        rig.board.side_to_move = rig.board.side_to_move.opposite();
        let other_side = CorrIdx::new(&rig.board, None);
        rig.board.side_to_move = rig.board.side_to_move.opposite();
        let quiet = parse_uci_move(&mut rig.board, "a2a3");
        for (result, effect) in [(200, 1), (-200, -1), (-mated(9), 0), (mated(9), 0)] {
            let Rig { board, engine, .. } = &mut rig;
            engine.corr.clear();
            for _ in 0..500 {
                update_correction(engine, board, &idx, 8, result, quiet, 0, Bound::Exact);
            }
            assert_eq!(engine.corr.apply(&idx, 0).signum(), effect, "result {result}");
            // What is good for one side is never good for the other.
            assert!(engine.corr.apply(&other_side, 0) * result <= 0, "result {result} for the other side");
        }
    });
}

#[test]
fn the_eval_never_grows_or_changes_sides_as_the_fifty_move_clock_runs() {
    let p = SearchParams::default();
    let mut board = Board::new();
    for raw in [-900, -30, 30, 900] {
        let mut last = raw;
        for clock in 0..=100 {
            board.halfmove_clock = clock;
            let now = scale_static_eval(&board, raw, &p);
            assert!(now.abs() <= last.abs() && now * raw >= 0, "{raw} at {clock}: {now}");
            last = now;
        }
    }
}

#[test]
fn a_new_game_forgets_everything() {
    big_stack(|| {
        let go = |rig: &mut Rig| {
            handle_go("go depth 7", &mut rig.board, &mut rig.engine);
            (rig.engine.last_search_nodes, LAST_SEARCH_SCORE.get())
        };
        let mut rig = Rig::new(QUIET);
        let fresh = go(&mut rig);
        assert_ne!(go(&mut rig), fresh, "nothing was learnt");
        for _ in 0..3 {
            go(&mut rig);
        }
        rig.set(QUIET);
        assert_eq!(go(&mut rig), fresh);
    });
}

// ---- Root and iterations ---------------------------------------------------

#[test]
fn an_iteration_s_score_lies_inside_its_window() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        for (fen, _) in &POSITIONS[..4] {
            for off in [-700, -100, 0, 100, 700] {
                rig.set(fen);
                let mut moves = rig.legal();
                let (score, _, _) = rig.root(4, -INF, INF, &mut moves);
                let mut result = 0;
                let key = rig.key();
                let nodes = record(|| {
                    let Rig { board, engine, search, path, .. } = &mut rig;
                    result = aspiration_search(board, 5, score + off, key, search, engine, &mut moves, path).0;
                });
                // Each pass over the root searches its first move with the whole
                // window, and the window only ever widens.
                let open = || nodes.iter().filter(|n| n.parent.is_none() && !n.cut_node);
                let alpha = open().map(|n| -n.beta).min().unwrap();
                let beta = open().map(|n| -n.alpha).max().unwrap();
                assert!(alpha < result && result < beta, "{result} in ({alpha}, {beta}), {off} off in {fen}");
            }
        }
    });
}

// ---- Limits, stopping and threads ------------------------------------------

/// Trees of searches stopped by a node limit at many different places.
fn stopped_trees() -> &'static [Tree] {
    static TREES: OnceLock<Vec<Tree>> = OnceLock::new();
    TREES.get_or_init(|| {
        big_stack(|| {
            let mut rig = Rig::new(QUIET);
            let mut trees = Vec::new();
            for (fen, _) in &POSITIONS[..6] {
                for limit in [301, 807, 1511, 2503] {
                    rig.set(fen);
                    rig.search.node_limit = limit;
                    trees.push(Tree { name: format!("{fen}, {limit} nodes"), nodes: record(|| rig.deepen(30)) });
                }
            }
            trees
        })
    })
}

#[test]
fn a_stopped_node_stores_nothing() {
    let mut cases = 0;
    for t in stopped_trees() {
        for (id, n) in t.nodes.iter().enumerate().filter(|(_, n)| n.stopped) {
            assert!(same_entry(n.entry, n.left), "{}", t.at(id));
            cases += (n.kind == Kind::Main && !n.children.is_empty()) as usize;
        }
    }
    assert!(cases > 0);
}

#[test]
fn a_node_limit_is_exact_and_every_node_is_counted_once() {
    for t in stopped_trees() {
        let limit: usize = t.name.rsplit(' ').nth(1).unwrap().parse().unwrap();
        // The root and a hand-over to quiescence are no new nodes.
        assert_eq!(t.nodes.iter().filter(|n| n.kind != Kind::Root && !n.handoff).count(), limit, "{}", t.name);
    }
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        for limit in [1, 2, 1000, 5000] {
            rig.set(QUIET);
            assert!(handle_go(&format!("go nodes {limit}"), &mut rig.board, &mut rig.engine).is_some());
            assert_eq!(rig.engine.last_search_nodes, limit);
        }
    });
}

#[test]
fn a_search_past_its_deadline_ends_within_one_clock_check() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        rig.search = Search::new(Some(Instant::now()));
        rig.negamax(30, -INF, INF, 1);
        assert!(rig.search.stop);
        // `should_stop` reads the clock every so many nodes; allow for more.
        assert!(rig.search.nodes <= 10_000, "{}", rig.search.nodes);
    });
}

#[test]
fn several_threads_share_one_node_limit_and_play_a_legal_move() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let threads = 4;
        rig.engine.set_threads(threads);
        for limit in [1u64, 30_000] {
            let mv = handle_go(&format!("go nodes {limit}"), &mut rig.board, &mut rig.engine).unwrap();
            assert!(parse_uci_move(&mut rig.board, &mv).is_some());
            let nodes = rig.engine.last_search_nodes;
            // Each thread reports in batches, so each may add a few.
            assert!(nodes >= limit && nodes <= limit + threads as u64 * 10_000, "{nodes} of {limit}");
        }
        // A finished main thread ends the others, however deep they are.
        rig.set("k7/8/3K4/8/8/8/8/7Q w - - 0 1");
        handle_go("go depth 8", &mut rig.board, &mut rig.engine);
        assert!(LAST_SEARCH_SCORE.get() > MATE_NEAR);
        assert_eq!(rig.engine.helpers.len(), threads - 1);
    });
}

#[test]
fn a_helper_thread_ends_when_the_main_thread_has_finished() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let smp = Arc::new(SmpShared::new(u64::MAX));
        smp.stop.store(true, Ordering::Relaxed);
        let (moves, key) = (rig.legal(), rig.key());
        helper_search(&mut rig.board, &mut rig.engine, rig.path.clone(), moves, 14, key, smp.clone(), 1, false);
        // Threads look at the shared state every so many nodes; allow for more.
        assert!(smp.nodes.load(Ordering::Relaxed) <= 10_000);
    });
}

/// With the node-fraction scale at 0 the soft target of an iteration is 0 ms,
/// so the search must end after it, however fast or slow the machine is.
#[test]
fn a_search_ends_after_the_iteration_that_reaches_its_soft_time() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        rig.engine.search_params.node_tm_scale = 0;
        let limit = NODE_TM_MIN_DEPTH + 2;
        // An hour on the clock: the hard limit is no part of this.
        let go = format!("go wtime 3600000 btime 3600000 depth {limit}");
        assert!(handle_go(&go, &mut rig.board, &mut rig.engine).is_some());
        assert!(LAST_SEARCH_DEPTH.get() < limit);
    });
}

// ---- The flow switches (search.rs, "Learning and steering from replies") ----
//
// Off by default, so each test turns its own on and compares with the same
// search with it off. `replies` starts out with notes left by other nodes, which
// must change nothing.

/// Every position one legal move after `POSITIONS`, the side to move not in
/// check and nothing learnt, searched by `run` with the switch off and on.
fn off_and_on(
    switch: impl Fn(&mut SearchParams) + Sync,
    stale: i32,
    run: impl Fn(&mut Rig) + Sync,
    mut compare: impl FnMut(&Rig, [&Tree; 2], &EngineState) + Send,
) {
    big_stack(|| {
        let (mut off, mut on) = (Rig::new(QUIET), Rig::new(QUIET));
        for rig in [&mut off, &mut on] {
            let p = &mut rig.engine.search_params;
            (p.fail_low_credit_pct, p.tt_cut_credit_pct) = (0, 0);
            (p.lmr_alpha_raised_1024, p.lmr_quick_refute_1024, p.lmr_slow_refute_1024) = (0, 0, 0);
        }
        switch(&mut on.engine.search_params);
        for (fen, _) in POSITIONS {
            off.set(fen);
            for first in off.legal() {
                let [a, b] = [&mut off, &mut on].map(|rig| {
                    rig.set(fen);
                    rig.make(first);
                    rig.search.replies = [stale; MAX_PLY];
                    let in_check = rig.board.is_in_check(rig.board.side_to_move);
                    let nodes = if in_check { Vec::new() } else { record(|| run(rig)) };
                    Tree { name: format!("{fen} {}", move_to_uci(first)), nodes }
                });
                if !a.nodes.is_empty() {
                    compare(&on, [&a, &b], &off.engine);
                }
            }
        }
    });
}

/// The slots of the quiet history in which two engines differ, for one side.
fn history_changes(a: &EngineState, b: &EngineState, side: Color) -> Vec<(Move, i16, i16)> {
    let mut changes = Vec::new();
    let (a, b) = (&a.history[color_index(side)], &b.history[color_index(side)]);
    for (x, y) in a.iter().flatten().zip(b.iter().flatten()) {
        for from in 0..64u8 {
            for to in 0..64u8 {
                let (x, y) = (x[from as usize][to as usize], y[from as usize][to as usize]);
                if x != y {
                    changes.push((Move::new(from, to, None, false, false), x, y));
                }
            }
        }
    }
    changes
}

fn same_squares(a: Move, b: Move) -> bool {
    (a.from(), a.to()) == (b.from(), b.to())
}

/// A quiet move that beats alpha because every reply failed earns the extra
/// credit, whether it cuts or not, for the side that played it; one refuted by
/// a static eval or the table earns none.
#[test]
fn a_fail_low_credits_the_quiet_move_before_it() {
    // Two plies deep: no other node of this side learns.
    let (mut credited, mut raises, mut without) = (0, 0, 0);
    for (alpha, width) in [(-60, 1), (-20, 1), (20, 1), (-60, 400), (-20, 400)] {
        off_and_on(
            |p| p.fail_low_credit_pct = 50,
            9,
            |rig| {
                let eval = rig.static_eval();
                rig.negamax(2, eval + alpha, eval + alpha + width, 3);
            },
            |rig, [off, on], old| {
                let p = on.parts(0);
                let deeper = |c: &usize| on.nodes[*c].children.iter().any(|&g| !on.parts(g).tried.is_empty() && on.nodes[g].kind == Kind::Main);
                if p.tried.is_empty() || p.tried.iter().any(|t| t.searches.iter().any(|c| deeper(c))) {
                    return;
                }
                assert_eq!(off.nodes.len(), on.nodes.len());
                let side = rig.board.side_to_move;
                let mut expected = Vec::new();
                let (mut alpha, beta) = on.nodes[0].window();
                for t in &p.tried {
                    let score = -on.nodes[*t.searches.last().unwrap()].score;
                    if score > alpha && !is_tactical_move(&rig.board, t.mv) {
                        let failed_low = |&&c: &&usize| {
                            let n = &on.nodes[c];
                            n.kind == Kind::Main && n.score <= n.window().0 && !on.parts(c).tried.is_empty()
                        };
                        match t.searches.iter().rev().find(failed_low) {
                            Some(&c) => expected.push((t.mv, history_bonus(on.move_depth(c, &on.parts(c))) / 2, score >= beta)),
                            None => without += 1,
                        }
                    }
                    alpha = alpha.max(score);
                }
                let changes = history_changes(old, &rig.engine, side);
                assert_eq!(changes.len(), expected.len(), "{}", on.at(0));
                for &(mv, credit, cut) in &expected {
                    let mut h = 0;
                    apply_gravity(&mut h, credit);
                    if cut {
                        apply_gravity(&mut h, history_bonus(2));
                        let &(_, _, got) = changes.iter().find(|c| same_squares(c.0, mv)).unwrap();
                        assert_eq!(got, h, "{} in {}", move_to_uci(mv), on.at(0));
                    } else {
                        // A later cutoff may have blamed it since.
                        let &(_, was, is) = changes.iter().find(|c| same_squares(c.0, mv)).unwrap();
                        assert!(is > was, "{} in {}", move_to_uci(mv), on.at(0));
                    }
                    credited += 1;
                    raises += !cut as usize;
                }
                assert!(history_changes(old, &rig.engine, side.opposite()).is_empty(), "the wrong side learnt: {}", on.at(0));
            },
        );
    }
    assert!(credited > 20 && raises > 0 && without > 0, "{credited} credited ({raises} without a cutoff), {without} not");
}

/// A table cutoff by a quiet move credits that move, for the side to move and
/// after the move before it; no other table result credits anything.
#[test]
fn a_table_cutoff_credits_its_quiet_move() {
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let mut quiets = 0;
        let fresh = EngineState::new();
        for (fen, _) in POSITIONS {
            rig.set(fen);
            for first in rig.legal() {
                let start = |rig: &mut Rig| {
                    rig.set(fen);
                    rig.engine.search_params.tt_cut_credit_pct = 50;
                    rig.make(first);
                };
                start(&mut rig);
                let side = rig.board.side_to_move;
                let check = rig.board.is_in_check(side) as i32;
                let Some(&mv) = rig.legal().first() else { continue };
                // The opponent's piece going back: only a key collision brings it here.
                let foreign = Move::new(first.to(), first.from(), None, false, false);
                for (bound, beta, best) in [
                    (Bound::Lower, TOLD, mv),
                    (Bound::Exact, TOLD, mv),
                    (Bound::Exact, TOLD + 1, mv),
                    (Bound::Upper, TOLD + 1, mv),
                    (Bound::Lower, TOLD, foreign),
                ] {
                    start(&mut rig);
                    rig.store(4, TOLD, 3, bound, Some(best), false);
                    assert_eq!(rig.negamax(3, beta - 1, beta, 3), TOLD);
                    let (board, engine) = (&rig.board, &rig.engine);
                    let mut h = 0;
                    if beta == TOLD && best == mv && !is_tactical_move(board, mv) {
                        apply_gravity(&mut h, history_bonus(3 + check) / 2);
                        quiets += 1;
                    }
                    let what = format!("{} after {} in {fen}", move_to_uci(best), move_to_uci(first));
                    let learnt = history_changes(&fresh, engine, side);
                    assert_eq!(learnt.len(), (h != 0) as usize, "{what}");
                    assert!(learnt.iter().all(|c| same_squares(c.0, mv)), "{what}");
                    let threats = history_threats(&node_threat_maps(board, &engine.search_params), &engine.search_params);
                    assert!(h == 0 || history_score(&engine.history, side, threats, mv) == h as i32, "{what}");
                    assert!(h == 0 || continuation_history_score(engine, board, Some(first), mv) > 0, "{what}");
                    assert!(history_changes(&fresh, engine, side.opposite()).is_empty(), "the wrong side learnt: {what}");
                }
            }
        }
        assert!(quiets > 0);
    });
}

/// More plies than any other term takes off.
const PLENTY: i32 = 64 * 1024;

/// The late quiets of a node three plies deep (the least that is reduced, and
/// nothing below it is), up to the first the switch searches to another depth,
/// which must be `depth`: `fires` says
/// from the moves before whether it should. Returns how often it did and did not.
/// `tabled`: the hash table refutes every move at once. `stale`: an old note.
fn reduced_when(
    depth: i32, stale: i32, switch: impl Fn(&mut SearchParams) + Sync, window: (i32, i32), tabled: bool, fires: impl Fn(&Tree, &[Tried]) -> bool + Sync,
) -> (usize, usize) {
    let (mut more, mut same) = (0, 0);
    off_and_on(
        switch,
        stale,
        |rig| {
            let eval = rig.static_eval();
            for mv in if tabled { rig.legal() } else { Vec::new() } {
                let undo = rig.board.make_move(mv);
                let key = board_hash(&rig.board, &rig.engine.zobrist);
                rig.board.undo_move(mv, undo);
                rig.engine.tt.store(key, 9, TOLD, None, Bound::Lower, None, false);
            }
            rig.negamax(3, eval + window.0, eval + window.1, 3);
        },
        |rig, [off, on], _| {
            let (p, q) = (off.parts(0), on.parts(0));
            let late = rig.engine.search_params.lmr_min_move_index;
            for i in 0..p.tried.len() {
                let first = |t: &Tree, p: &Parts| p.tried.get(i).map(|m| (m.mv, t.nodes[m.searches[0]].depth));
                let ((mv, was), Some((mv_on, is))) = (first(off, &p).unwrap(), first(on, &q)) else { return };
                assert_eq!(mv, mv_on, "{}", off.at(0));
                let reducible = i >= late && !is_tactical_move(&rig.board, mv);
                if reducible && fires(off, &p.tried[..i]) {
                    assert_eq!(is, depth, "{} (was {was}) in {}", move_to_uci(mv), off.at(0));
                    if was != is {
                        more += 1;
                        return;
                    }
                } else {
                    assert_eq!(is, was, "{} in {}", move_to_uci(mv), off.at(0));
                    same += reducible as usize;
                }
                // Below a check three plies are left, and the switch acts there too.
                let told = |t: &Tree, p: &Parts| p.tried[i].searches.iter().map(|&c| t.nodes[c].score).collect::<Vec<_>>();
                if told(off, &p) != told(on, &q) {
                    return;
                }
            }
        },
    );
    (more, same)
}

#[test]
fn late_quiets_are_reduced_more_only_after_a_raised_alpha() {
    let raised = |t: &Tree, before: &[Tried]| {
        before.iter().any(|m| -t.nodes[*m.searches.last().unwrap()].score > t.nodes[0].window().0)
    };
    let (more, same) = reduced_when(1, REPLY_AT_ONCE, |p| p.lmr_alpha_raised_1024 = PLENTY, (-60, 600), false, raised);
    assert!(more > 20, "{more}");
    // Below a window out of reach nothing is raised and nothing may change.
    let (none, others) = reduced_when(1, REPLY_AT_ONCE, |p| p.lmr_alpha_raised_1024 = PLENTY, (300, 900), false, raised);
    assert!(same + others > 20 && none < more, "{same} {others} {none}");
}

#[test]
fn late_quiets_are_reduced_more_only_after_a_run_of_quick_refutations() {
    let at_once = |t: &Tree, m: &Tried| {
        let c = *m.searches.last().unwrap();
        let (n, p) = (&t.nodes[c], t.parts(c));
        let told = n.children.is_empty()
            && null_window(n)
            && n.entry.is_some_and(|e| {
                !matches!(e.bound, Bound::Upper) && e.depth as i32 >= n.depth && score_from_tt(e.score, n.ply) == n.score
            });
        n.kind == Kind::Main && n.fails_high() && (told || (p.tried.len() == 1 && p.handoff.is_none()))
    };
    let run = |t: &Tree, before: &[Tried]| {
        before.len() >= QUICK_REFUTE_STREAK as usize
            && before[before.len() - QUICK_REFUTE_STREAK as usize..].iter().all(|m| at_once(t, m))
    };
    let (mut more, mut same) = (0, 0);
    for alpha in [-20, 20, 60] {
        let (m, s) = reduced_when(1, REPLY_AT_ONCE, |p| p.lmr_quick_refute_1024 = PLENTY, (alpha, alpha + 1), false, run);
        (more, same) = (more + m, same + s);
    }
    assert!(more > 20 && same > 20, "{more} {same}");
    let (tabled, _) = reduced_when(1, REPLY_AT_ONCE, |p| p.lmr_quick_refute_1024 = PLENTY, (300, 301), true, run);
    assert!(tabled > 20, "{tabled}");
}

#[test]
fn late_quiets_are_reduced_less_only_after_a_slow_refutation() {
    let slow = |t: &Tree, before: &[Tried]| {
        before.iter().any(|m| {
            let c = *m.searches.last().unwrap();
            let p = t.parts(c);
            t.nodes[c].kind == Kind::Main && t.nodes[c].fails_high() && p.tried.len() > 1
        })
    };
    let (mut less, mut same) = (0, 0);
    for alpha in [-20, 20, 60] {
        // Not reduced at all: two plies are left of three.
        let (l, s) = reduced_when(2, REPLY_LATER, |p| p.lmr_slow_refute_1024 = PLENTY, (alpha, alpha + 1), false, slow);
        (less, same) = (less + l, same + s);
    }
    assert!(less > 20 && same > 20, "{less} {same}");
    let (tabled, _) = reduced_when(2, REPLY_LATER, |p| p.lmr_slow_refute_1024 = PLENTY, (300, 301), true, slow);
    assert_eq!(tabled, 0);
}
