//! One search tree for all threads (`SharedTree`), the alternative to Lazy
//! SMP's one tree a thread.
//!
//! The main thread searches as if alone. At every node deep enough
//! (`SplitDepth`), once the first move has been searched, it opens the node
//! as a *join point*: from then on the node's moves come from one common
//! list under a lock, with one move count, one alpha and one best score, and
//! a thread without work may join and take the next move. The pruning rules
//! and reductions see the common count, so a move is treated as one thread
//! would have treated it. A cutoff marks the point; everybody below it
//! unwinds, just as at the end of the search.
//!
//! A thread that finds no more moves at a point it opened waits for those
//! still inside, and meanwhile joins points below its own ("helpful
//! master"): that way it is never kept away from its own node by work the
//! node does not depend on, and waits only ever point down the tree, so
//! there is no deadlock.
//!
//! Points live in a pool that lasts for the whole `go`, so that a stale look
//! at one is harmless; joining takes its lock and checks that it is open.
use super::*;
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering::*};

/// Slots for the positions being searched (a power of two).
const BUSY: usize = 1 << 12;

/// Join points one thread can have open at a time.
const LEVELS: usize = 40;

pub(crate) static ON: AtomicBool = AtomicBool::new(false);
/// Least depth of a node that is opened.
pub(crate) static SPLIT_DEPTH: AtomicI32 = AtomicI32::new(2);
/// 1 = all threads learn into the main thread's tables; 0 = each into its own.
pub(crate) static COMMON: AtomicI32 = AtomicI32::new(0);
/// Preference among open points, in 1/8 ply of depth: for nodes expected to
/// have all moves searched, and against each thread already inside.
pub(crate) static ALL_BONUS: AtomicI32 = AtomicI32::new(8);
pub(crate) static CROWD: AtomicI32 = AtomicI32::new(4);
/// Moves an expected cut node must have searched before others may join.
pub(crate) static CUT_MOVES: AtomicI32 = AtomicI32::new(1);
/// Least depth at which the root is opened (0 = never).
pub(crate) static ROOT_DEPTH: AtomicI32 = AtomicI32::new(5);
/// Preference against points below an expected cut node whose moves are being
/// searched side by side, per such node (1/8 ply): one of them may end it all.
pub(crate) static DOUBT: AtomicI32 = AtomicI32::new(0);
/// Nodes below this depth are opened only while some thread looks for work.
pub(crate) static EAGER: AtomicI32 = AtomicI32::new(0);
/// Most threads in a point: 1 + depth * this / 8 (0 = no limit). Small nodes
/// have small jobs, and their lock gets busy.
pub(crate) static CAP: AtomicI32 = AtomicI32::new(6);
/// Least depth at which a move is put off while its position is being searched
/// elsewhere in the tree (a transposition; 0 = never).
pub(crate) static DEFER: AtomicI32 = AtomicI32::new(0);
/// Test: use the split code with one thread, too; its tree must be the plain one.
pub(crate) static SOLO: AtomicBool = AtomicBool::new(false);
pub(crate) static STATS: AtomicBool = AtomicBool::new(false);

pub(crate) fn set(name: &str, v: i32) -> bool {
    let a = match name {
        "sharedtree" => {
            ON.store(v != 0, Relaxed);
            return true;
        }
        "treesolo" => {
            SOLO.store(v != 0, Relaxed);
            return true;
        }
        "treestats" => {
            STATS.store(v != 0, Relaxed);
            return true;
        }
        "splitdepth" => &SPLIT_DEPTH,
        "treecommon" => &COMMON,
        "treeallbonus" => &ALL_BONUS,
        "treecrowd" => &CROWD,
        "treecutmoves" => &CUT_MOVES,
        "treedoubt" => &DOUBT,
        "treeeager" => &EAGER,
        "treecap" => &CAP,
        "treedefer" => &DEFER,
        "treerootdepth" => &ROOT_DEPTH,
        _ => return false,
    };
    a.store(v, Relaxed);
    true
}

/// What the split code needs to know of a node; fixed while it is open.
#[derive(Clone, Copy)]
pub(super) struct Node {
    pub depth: i32,
    pub beta: i32,
    pub ply: usize,
    pub key: u64,
    pub prev_move: Option<Move>,
    pub cut_node: bool,
    pub pv_node: bool,
    pub tt_pv: bool,
    pub in_check: bool,
    pub improving: bool,
    pub full: i32,
    pub static_eval: Option<i32>,
    pub node_futility: i32,
    pub killers: [Option<Move>; 2],
    pub counter_move: Option<Move>,
    pub pawn_slot: Option<usize>,
    pub excluded: Option<Move>,
}

/// The node's running state, common to all threads in it.
pub(super) struct Common {
    pub best: i32,
    pub best_move: Option<Move>,
    pub idx: usize,
    pub futile_node: bool,
    /// The move that cut the node off, and whether it is a quiet.
    pub cut_by: Option<(Move, bool)>,
    picker: *mut MovePicker,
    check_info: Option<CheckInfo>,
    /// Root only: the moves, in order.
    root_moves: Vec<Move>,
    /// Moves put off (`DEFER`).
    late: Vec<Pick>,
}

/// Copied by a thread that joins.
struct Path {
    board: Option<Board>,
    rep: Vec<u64>,
    null_idx: usize,
    se_ext: u8,
    static_evals: [i32; 2],
    killers: [[Option<Move>; 2]; 3],
    root_move: usize,
}

#[repr(align(128))]
pub(super) struct Point {
    /// Set once by the cutoff (or never), read by everybody below.
    cut: AtomicBool,
    /// The point its owner was working in when it opened this one.
    parent: AtomicPtr<Point>,
    lock: Lock,
    /// Threads inside, the owner included.
    inside: AtomicUsize,
    alpha: AtomicI32,
    /// Moves are left. Changed under the lock.
    more: AtomicBool,
    node: UnsafeCell<Node>,
    common: UnsafeCell<Common>,
    path: UnsafeCell<Path>,
}

#[repr(align(128))]
struct Lock(AtomicBool);

impl Lock {
    #[inline]
    fn take(&self) -> Held<'_> {
        while self.0.compare_exchange_weak(false, true, Acquire, Relaxed).is_err() {
            while self.0.load(Relaxed) {
                std::hint::spin_loop();
            }
        }
        Held(self)
    }
}

struct Held<'a>(&'a Lock);

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0 .0.store(false, Release);
    }
}

/// How much an open point wants company; 0 = closed. One line a thread.
#[repr(align(128))]
struct Adverts([AtomicI32; LEVELS]);

#[repr(align(128))]
struct Hungry(AtomicI32);

#[derive(Default)]
#[repr(align(128))]
pub(super) struct Counts {
    pub opened: AtomicU64,
    pub joined: AtomicU64,
    pub idle_ns: AtomicU64,
    pub wait_ns: AtomicU64,
    pub lost_nodes: AtomicU64,
}

/// What the threads of one `go` share.
pub(super) struct Team {
    points: Vec<Vec<Point>>,
    adverts: Vec<Adverts>,
    counts: Vec<Counts>,
    /// Nodes that threads other than the main one spent under each root move.
    pub root_nodes: Vec<AtomicU64>,
    /// Set when the search ends; polled by everybody.
    pub stop: AtomicBool,
    deadline: Option<Instant>,
    stop_on_input_close: bool,
    split_depth: i32,
    all_bonus: i32,
    eager: i32,
    /// Threads looking for work.
    hungry: Hungry,
    defer: i32,
    busy: Vec<AtomicU64>,
    cap: i32,
    crowd: i32,
    doubt: i32,
    cut_moves: usize,
}

// SAFETY: `node` and `path` are written by the owner before the point opens
// (under the lock) and only read while it is open; `common` is used under the
// lock only, or by the owner once it is alone. The picker pointer in it points
// into the frame of the owner, which leaves only after all others have.
unsafe impl Sync for Team {}
unsafe impl Send for Team {}

impl Team {
    pub(super) fn new(n: usize, deadline: Option<Instant>, stop_on_input_close: bool) -> Self {
        let blank = Node {
            depth: 0, beta: 0, ply: 0, key: 0, prev_move: None, cut_node: false, pv_node: false, tt_pv: false, in_check: false,
            improving: false, full: 0, static_eval: None, node_futility: 0, killers: [None; 2], counter_move: None, pawn_slot: None, excluded: None,
        };
        let point = |_| Point {
            cut: AtomicBool::new(false),
            parent: AtomicPtr::new(std::ptr::null_mut()),
            lock: Lock(AtomicBool::new(false)),
            inside: AtomicUsize::new(0),
            alpha: AtomicI32::new(0),
            more: AtomicBool::new(false),
            node: UnsafeCell::new(blank),
            common: UnsafeCell::new(Common {
                best: 0, best_move: None, idx: 0, futile_node: false, cut_by: None, picker: std::ptr::null_mut(), check_info: None, root_moves: Vec::new(), late: Vec::new(),
            }),
            path: UnsafeCell::new(Path {
                board: None, rep: Vec::new(), null_idx: 0, se_ext: 0, static_evals: [NO_EVAL; 2], killers: [[None; 2]; 3], root_move: 0,
            }),
        };
        Self {
            points: (0..n).map(|_| (0..LEVELS).map(point).collect()).collect(),
            adverts: (0..n).map(|_| Adverts(std::array::from_fn(|_| AtomicI32::new(0)))).collect(),
            counts: (0..n).map(|_| Counts::default()).collect(),
            root_nodes: (0..64 * 64).map(|_| AtomicU64::new(0)).collect(),
            stop: AtomicBool::new(false),
            deadline,
            stop_on_input_close,
            split_depth: SPLIT_DEPTH.load(Relaxed),
            all_bonus: ALL_BONUS.load(Relaxed),
            eager: EAGER.load(Relaxed),
            hungry: Hungry(AtomicI32::new(0)),
            defer: DEFER.load(Relaxed),
            busy: (0..if DEFER.load(Relaxed) > 0 { BUSY } else { 0 }).map(|_| AtomicU64::new(0)).collect(),
            cap: CAP.load(Relaxed),
            crowd: CROWD.load(Relaxed),
            doubt: DOUBT.load(Relaxed),
            cut_moves: CUT_MOVES.load(Relaxed).max(1) as usize,
        }
    }

    /// Looks at the clock and the input; for threads that wait or join.
    fn check_clock(&self) -> bool {
        if stop_requested()
            || (self.stop_on_input_close && INPUT_CLOSED.load(Relaxed))
            || self.deadline.is_some_and(|dl| Instant::now() >= dl)
        {
            self.stop.store(true, Relaxed);
        }
        self.stop.load(Relaxed)
    }

    pub(super) fn report(&self) {
        let sum = |f: fn(&Counts) -> &AtomicU64| self.counts.iter().map(|c| f(c).load(Relaxed)).sum::<u64>();
        println!(
            "info string tree opened {} joined {} idle_us {} wait_us {} lost_nodes {}",
            sum(|c| &c.opened), sum(|c| &c.joined), sum(|c| &c.idle_ns) / 1000, sum(|c| &c.wait_ns) / 1000, sum(|c| &c.lost_nodes)
        );
    }
}

/// A thread's place in the team. `team` is null outside `SharedTree`.
pub(super) struct Seat {
    team: *const Team,
    me: usize,
    /// The innermost point this thread works in.
    point: *const Point,
    /// Points it has open.
    open: usize,
    /// The root move it works under.
    pub root_move: usize,
}

impl Seat {
    pub(super) const NONE: Seat = Seat { team: std::ptr::null(), me: 0, point: std::ptr::null(), open: 0, root_move: 0 };

    #[inline(always)]
    pub(super) fn team(&self) -> Option<&'static Team> {
        // SAFETY: the team outlives the search it is set for (`seat`).
        unsafe { self.team.as_ref() }
    }

    /// Announces that the position is being searched; the slot to clear later.
    #[inline]
    pub(super) fn mark(&self, key: u64, depth: i32) -> Option<&'static AtomicU64> {
        let team = self.team()?;
        if team.defer == 0 || depth < team.defer - 1 {
            return None;
        }
        let slot = &team.busy[(key >> 40) as usize & (BUSY - 1)];
        (slot.load(Relaxed) == 0).then(|| {
            slot.store(key, Relaxed);
            slot
        })
    }

    /// Whether a node of this depth is worth opening now.
    #[inline]
    pub(super) fn wants(&self, depth: i32) -> bool {
        self.team().is_some_and(|t| depth >= t.eager || t.hungry.0.load(Relaxed) > 0)
    }

    /// The search ended, or a node above the current one was cut off.
    #[inline]
    pub(super) fn must_stop(&self) -> bool {
        self.team().is_some_and(|t| t.stop.load(Relaxed)) || cut_above(self.point)
    }
}

/// Is `p` or a point above it cut off? `p` must be null or a point the caller
/// is inside of, or whose lock it holds while it is open: then the points
/// above are open too, as their threads cannot leave before those below.
#[inline]
fn cut_above(mut p: *const Point) -> bool {
    // SAFETY: points of the pool, which outlives the search.
    while let Some(q) = unsafe { p.as_ref() } {
        if q.cut.load(Relaxed) {
            return true;
        }
        p = q.parent.load(Relaxed);
    }
    false
}

fn is_below(mut p: *const Point, top: *const Point) -> bool {
    for _ in 0..2 * MAX_PLY {
        if p == top {
            return true;
        }
        // SAFETY: as in `cut_above`.
        match unsafe { p.as_ref() } {
            Some(q) => p = q.parent.load(Relaxed),
            None => return false,
        }
    }
    false
}

impl Search {
    /// Gives this search a place in the team, which must outlive it.
    pub(super) fn seat(&mut self, team: &Team, me: usize) {
        self.seat = Seat { team, me, ..Seat::NONE };
        self.split_depth = team.split_depth;
        self.check_mask = 7;
    }
}

pub(super) enum Outcome {
    /// No place left for another point: go on alone.
    Alone,
    Stopped,
    Cut,
    Done,
}

struct Pick {
    mv: Move,
    stage: Stage,
    quiet: bool,
    idx: usize,
    prune_exempt: bool,
    quiet_history: i32,
    quiet_continuation: i32,
    coupled_history: i32,
    is_capture: bool,
}

/// Opens the node and searches its remaining moves, with whoever joins. On
/// return the caller is alone in it again and `common` holds the result.
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn split(
    node: Node,
    board: &mut Board,
    search: &mut Search,
    engine: &mut EngineState,
    rep_stack: &mut Vec<u64>,
    alpha: &mut i32,
    common: &mut (i32, Option<Move>, usize, bool, Option<(Move, bool)>),
    picker: Option<&mut MovePicker>,
    root_moves: &[Move],
) -> Outcome {
    let team = search.seat.team().unwrap();
    let (me, level) = (search.seat.me, search.seat.open);
    if level == LEVELS {
        return Outcome::Alone;
    }
    let p = &team.points[me][level];
    let at = level;
    {
        let _held = p.lock.take();
        // SAFETY: the point is closed and empty and we hold its lock.
        let (n, c, path) = unsafe { (&mut *p.node.get(), &mut *p.common.get(), &mut *p.path.get()) };
        *n = node;
        (c.best, c.best_move, c.idx, c.futile_node) = (common.0, common.1, common.2, common.3);
        c.cut_by = None;
        c.check_info = None;
        c.picker = picker.map_or(std::ptr::null_mut(), |k| k as *mut _);
        c.late.clear();
        c.root_moves.clear();
        c.root_moves.extend_from_slice(root_moves);
        let net = board.nnue.take();
        path.board = Some(board.clone());
        board.nnue = net;
        path.rep.clone_from(rep_stack);
        path.null_idx = search.null_idx;
        path.se_ext = search.se_ext[node.ply];
        path.static_evals = [if node.ply > 0 { search.static_evals[node.ply - 1] } else { NO_EVAL }, search.static_evals[node.ply]];
        for (i, k) in path.killers.iter_mut().enumerate() {
            *k = search.killers.get(node.ply + 1 + i).copied().unwrap_or_default();
        }
        path.root_move = search.seat.root_move;
        p.cut.store(false, Relaxed);
        p.parent.store(search.seat.point as *mut _, Relaxed);
        p.alpha.store(*alpha, Relaxed);
        p.inside.store(1, Relaxed);
        p.more.store(true, Relaxed);
        advertise(team, me, at, p, 1);
    }
    let above = std::mem::replace(&mut search.seat.point, p);
    search.seat.open += 1;
    team.counts[me].opened.fetch_add(1, Relaxed);

    work(p, team, me, at, board, search, engine, rep_stack);

    // Wait for the others, and help them.
    if p.inside.load(Acquire) > 1 {
        let start = Instant::now();
        let mut helped = 0;
        let mut spins = 0u32;
        team.hungry.0.fetch_add(1, Relaxed);
        while p.inside.load(Acquire) > 1 {
            if !search.stop && !cut_above(p) {
                let t = Instant::now();
                if join_any(team, me, Some(p), node.ply == 0, search, engine, &mut board.nnue) {
                    helped += t.elapsed().as_nanos() as u64;
                    // What stopped that work may lie below this point.
                    search.stop = team.stop.load(Relaxed) || cut_above(above);
                    continue;
                }
            }
            spins += 1;
            if spins % 512 == 0 {
                team.check_clock();
            }
            std::hint::spin_loop();
        }
        team.hungry.0.fetch_sub(1, Relaxed);
        team.counts[me].wait_ns.fetch_add((start.elapsed().as_nanos() as u64).saturating_sub(helped), Relaxed);
    }
    search.seat.open -= 1;
    search.seat.point = above;
    // SAFETY: the point is closed and nobody else is inside.
    let c = unsafe { &mut *p.common.get() };
    *alpha = p.alpha.load(Relaxed);
    *common = (c.best, c.best_move, c.idx, c.futile_node, c.cut_by);
    if team.stop.load(Relaxed) || cut_above(above) {
        search.stop = true;
        return Outcome::Stopped;
    }
    search.stop = false;
    if c.cut_by.is_some() { Outcome::Cut } else { Outcome::Done }
}

/// Says how much the point wants company (its lock is held).
fn advertise(team: &Team, owner: usize, level: usize, p: &Point, inside: i32) {
    // SAFETY: under the lock.
    let (n, idx) = unsafe { (&*p.node.get(), (*p.common.get()).idx) };
    let mut doubts = 0;
    if team.doubt != 0 {
        let mut q = p.parent.load(Relaxed) as *const Point;
        // SAFETY: the point is open, and so are those above it.
        while let Some(r) = unsafe { q.as_ref() } {
            // SAFETY: fixed while the point is open.
            doubts += (unsafe { (*r.node.get()).cut_node } && r.inside.load(Relaxed) > 1) as i32;
            q = r.parent.load(Relaxed);
        }
    }
    let want = if !p.more.load(Relaxed) || n.cut_node && idx < team.cut_moves || team.cap > 0 && inside > n.depth * team.cap / 8 {
        0
    } else {
        let all = if n.cut_node { 0 } else { team.all_bonus };
        (64 + n.depth * 8 + all - team.crowd * inside - team.doubt * doubts).max(1)
    };
    team.adverts[owner].0[level].store(want, Relaxed);
}

/// Joins the most wanted open point (below `under`, if given) and works there
/// until it has nothing left. False if there was none.
fn join_any(
    team: &'static Team,
    me: usize,
    under: Option<&Point>,
    count: bool,
    search: &mut Search,
    engine: &mut EngineState,
    net: &mut Option<Box<nnue::NnueState>>,
) -> bool {
    let mut list = [(0i32, 0u16, 0u16); 64];
    let mut n = 0;
    for (w, a) in team.adverts.iter().enumerate() {
        if w == me {
            continue;
        }
        for (l, want) in a.0.iter().enumerate() {
            let want = want.load(Relaxed);
            if want > 0 && n < list.len() && under.is_none_or(|u| is_below(&team.points[w][l], u)) {
                list[n] = (want, w as u16, l as u16);
                n += 1;
            }
        }
    }
    let list = &mut list[..n];
    list.sort_unstable_by(|a, b| b.cmp(a));
    for &(_, w, l) in list.iter() {
        let (w, l) = (w as usize, l as usize);
        let p = &team.points[w][l];
        {
            let _held = p.lock.take();
            if team.adverts[w].0[l].load(Relaxed) == 0 || !p.more.load(Relaxed) || cut_above(p) || under.is_some_and(|u| !is_below(p, u)) {
                continue;
            }
            let inside = p.inside.fetch_add(1, Relaxed) + 1;
            advertise(team, w, l, p, inside as i32);
        }
        team.counts[me].joined.fetch_add(1, Relaxed);
        team.hungry.0.fetch_sub(1, Relaxed);
        // SAFETY: we are inside, so the point stays open and these fixed.
        let (node, path) = unsafe { (&*p.node.get(), &*p.path.get()) };
        let mut board = path.board.clone().unwrap();
        board.nnue = net.take().map(|mut st| {
            st.push_jump(&board);
            st
        });
        let mut rep = path.rep.clone();
        let saved = (search.seat.point, search.null_idx, search.seat.root_move, search.nodes);
        search.seat.point = p;
        search.seat.root_move = path.root_move;
        search.null_idx = path.null_idx;
        search.se_ext[node.ply] = path.se_ext;
        if node.ply > 0 {
            search.static_evals[node.ply - 1] = path.static_evals[0];
        }
        search.static_evals[node.ply] = path.static_evals[1];
        for (i, k) in path.killers.iter().enumerate() {
            if let Some(slot) = search.killers.get_mut(node.ply + 1 + i) {
                *slot = *k;
            }
        }
        work(p, team, w, l, &mut board, search, engine, &mut rep);
        if count && node.ply > 0 {
            team.root_nodes[path.root_move].fetch_add(search.nodes - saved.3, Relaxed);
        }
        *net = board.nnue.take().map(|mut st| {
            st.pop();
            st
        });
        (search.seat.point, search.null_idx, search.seat.root_move) = (saved.0, saved.1, saved.2);
        let _held = p.lock.take();
        let inside = p.inside.load(Relaxed) - 1;
        advertise(team, w, l, p, inside as i32);
        p.inside.store(inside, Release);
        team.hungry.0.fetch_add(1, Relaxed);
        return true;
    }
    false
}

/// Takes and searches moves of `p` until none is left or the node is cut off
/// or the search has to unwind further (`search.stop` stays set).
fn work(
    p: &Point,
    team: &'static Team,
    owner: usize,
    level: usize,
    board: &mut Board,
    search: &mut Search,
    engine: &mut EngineState,
    rep_stack: &mut Vec<u64>,
) {
    // SAFETY: the caller is inside.
    let node = unsafe { &*p.node.get() };
    let mut held = p.lock.take();
    loop {
        let pick = {
            let _held = held;
            // SAFETY: under the lock.
            let c = unsafe { &mut *p.common.get() };
            let alpha = p.alpha.load(Relaxed);
            let pick = if !p.more.load(Relaxed) {
                None
            } else if node.ply == 0 {
                let mv = c.root_moves.get(c.idx).copied();
                mv.map(|mv| {
                    c.idx += 1;
                    Pick { mv, stage: Stage::Quiet, quiet: false, idx: c.idx - 1, prune_exempt: false, quiet_history: 0, quiet_continuation: 0, coupled_history: 0, is_capture: false }
                })
            } else {
                // SAFETY: the owner's frame is alive, see `Team`.
                let picker = unsafe { &mut *c.picker };
                pick_move(node, c, picker, alpha, board, engine, team)
            };
            if pick.is_none() {
                p.more.store(false, Relaxed);
            }
            if pick.is_none() || node.cut_node {
                advertise(team, owner, level, p, p.inside.load(Relaxed) as i32);
            }
            pick
        };
        let Some(pick) = pick else { return };
        let before = search.nodes;
        let score = if node.ply == 0 {
            let score = search_root_move(p, node, &pick, board, search, engine, rep_stack);
            let slot = root_node_index(pick.mv);
            team.root_nodes[slot].fetch_add(search.nodes - before, Relaxed);
            score
        } else {
            search_move(p, node, &pick, board, search, engine, rep_stack)
        };
        if search.stop {
            team.counts[search.seat.me].lost_nodes.fetch_add(search.nodes - before, Relaxed);
            // Whatever the reason, the node is finished: nobody may join any
            // more (its owner could be about to leave).
            {
                let _held = p.lock.take();
                p.more.store(false, Relaxed);
                advertise(team, owner, level, p, 0);
            }
            // SAFETY: as in `cut_above`.
            if team.stop.load(Relaxed) || cut_above(p.parent.load(Relaxed)) {
                return;
            }
            debug_assert!(p.cut.load(Relaxed));
            search.stop = false;
            return;
        }
        held = p.lock.take();
        // SAFETY: under the lock.
        let c = unsafe { &mut *p.common.get() };
        if p.cut.load(Relaxed) {
            return;
        }
        if score > c.best {
            c.best = score;
            c.best_move = Some(pick.mv);
        }
        if score > p.alpha.load(Relaxed) {
            p.alpha.store(score, Relaxed);
        }
        if p.alpha.load(Relaxed) >= node.beta {
            c.cut_by = Some((pick.mv, pick.quiet));
            p.more.store(false, Relaxed);
            p.cut.store(true, Relaxed);
            advertise(team, owner, level, p, 0);
            return;
        }
        if node.ply > 0 {
            // SAFETY: the owner's frame is alive, and we hold the lock.
            let bufs = unsafe { &mut (*c.picker).bufs };
            if pick.quiet {
                bufs.quiets_tried.push(pick.mv);
            } else if pick.is_capture {
                bufs.captures_tried.push(pick.mv);
            }
        }
    }
}

/// The next move that the pruning rules of `negamax_body` leave, at the
/// common move count. The same rules in the same order.
fn pick_move(n: &Node, c: &mut Common, picker: &mut MovePicker, alpha: i32, board: &Board, engine: &EngineState, team: &Team) -> Option<Pick> {
    let params = &engine.search_params;
    let (depth, beta, killers, counter_move) = (n.depth, n.beta, n.killers, n.counter_move);
    let side = board.side_to_move;
    let null_window = beta - alpha <= 1;
    let lmp_limit = match depth {
        1 => params.lmp_limit_d1,
        2 => params.lmp_limit_d2,
        3 => params.lmp_limit_d3,
        _ => usize::MAX,
    };
    loop {
        if c.futile_node && picker.quiets_next() {
            let ci = c.check_info.get_or_insert_with(|| CheckInfo::new(board));
            let special = |mv: Move| {
                let m = Some(mv);
                m == killers[0] || m == killers[1] || m == counter_move || m == n.excluded || ci.gives_check(board, mv)
            };
            if !picker.bufs.unscored_quiets.iter().any(|&mv| special(mv)) {
                picker.bufs.unscored_quiets.clear();
                if c.best <= -(MATE_SCORE - 1000) || c.idx < lmp_limit.max(1) {
                    c.best = c.best.max(n.node_futility);
                }
            }
        }
        let Some((mv, stage)) = picker.next(board, engine) else {
            let mut k = c.late.pop()?;
            k.idx = c.idx;
            c.idx += 1;
            return Some(k);
        };
        if Some(mv) == n.excluded {
            continue;
        }
        let quiet = matches!(stage, Stage::PriorityQuiet | Stage::Quiet);
        let quiet_history = if quiet { history_score(&engine.history, side, picker.threats, mv) } else { 0 };
        let quiet_continuation = if quiet { continuation_history_score(engine, board, n.prev_move, mv) } else { 0 };
        let prune_exempt = quiet && (Some(mv) == killers[0] || Some(mv) == killers[1] || Some(mv) == counter_move);
        let coupled_history = quiet_history
            + quiet_continuation
            + if quiet && n.pawn_slot.is_some() {
                pawn_history_score(engine, board, n.pawn_slot, mv) * crate::tunables::pawn_hist_coupled_pct() / 100
            } else {
                0
            };
        let prunable = quiet && !prune_exempt && !n.in_check && null_window;
        if prunable && depth <= 3 && c.best > -(MATE_SCORE - 1000) {
            let mut limit = lmp_limit;
            if crate::tunables::lmp_hist_mul_16() != 0 {
                let shift = coupled_history * crate::tunables::lmp_hist_mul_16() / (16 * HIST_UNIT);
                limit = (limit as i32 + shift).max(1) as usize;
            }
            if c.idx >= limit.max(1) {
                if crate::tunables::lmp_hist_mul_16() == 0 {
                    picker.bufs.quiets.clear();
                }
                continue;
            }
        }
        if prunable && depth <= crate::tunables::futility_max_depth() {
            let history_margin = coupled_history * crate::tunables::futility_hist_mul() / HIST_UNIT;
            let futility_value = n.node_futility.saturating_add(history_margin);
            if futility_value <= alpha {
                let ci = c.check_info.get_or_insert_with(|| CheckInfo::new(board));
                if !ci.gives_check(board, mv) {
                    c.best = c.best.max(futility_value);
                    if c.futile_node {
                        c.futile_node = false;
                        picker.retain_quiets(|mv| {
                            let m = Some(mv);
                            m == killers[0] || m == killers[1] || m == counter_move || ci.gives_check(board, mv)
                        });
                    }
                    continue;
                }
            }
        }
        if prunable && depth <= crate::tunables::see_quiet_max_depth() && c.best > -(MATE_SCORE - 1000) {
            let history_margin = coupled_history * crate::tunables::see_quiet_hist_mul() / HIST_UNIT;
            let threshold = -(crate::tunables::see_quiet_margin() * depth * depth + history_margin);
            let attacked = picker.maps.all;
            let safe = threshold <= 0 && attacked != 0 && attacked & (1 << mv.from() | 1 << mv.to()) == 0;
            if !safe && !see_ge(board, mv, threshold) {
                continue;
            }
        }
        if stage == Stage::BadCapture
            && !n.in_check
            && !(depth == 1
                && board.squares[mv.from() as usize].is_some_and(|p| p.kind == PieceType::Rook)
                && board.squares[mv.to() as usize].is_some_and(|p| matches!(p.kind, PieceType::Knight | PieceType::Bishop)))
            && null_window
            && depth <= crate::tunables::see_capture_max_depth()
            && c.best > -(MATE_SCORE - 1000)
            && !see_ge(
                board,
                mv,
                -crate::tunables::see_capture_margin() * depth - capture_history_score(engine, side, board, mv) / crate::tunables::capture_history_see_div(),
            )
        {
            continue;
        }
        let k = Pick {
            mv, stage, quiet, idx: c.idx, prune_exempt, quiet_history, quiet_continuation, coupled_history,
            is_capture: is_capture_move(board, mv),
        };
        if team.defer > 0 && depth >= team.defer {
            let child = approx_child_hash(n.key, board, mv, &engine.zobrist);
            if team.busy[(child >> 40) as usize & (BUSY - 1)].load(Relaxed) == child {
                c.late.push(k);
                continue;
            }
        }
        c.idx += 1;
        return Some(k);
    }
}

/// Searches one move after the first, as `negamax_body` does. Alpha is the
/// node's, read again before each search.
fn search_move(p: &Point, n: &Node, k: &Pick, board: &mut Board, search: &mut Search, engine: &mut EngineState, rep_stack: &mut Vec<u64>) -> i32 {
    let (depth, ply, beta, mv, quiet, idx, cut_node) = (n.depth, n.ply, n.beta, k.mv, k.quiet, k.idx, n.cut_node);
    if ply + 1 < MAX_PLY {
        search.se_ext[ply + 1] = search.se_ext[ply];
    }
    let early = prefetch_child(n.key, board, mv, engine);
    let undo = board.make_move(mv);
    let child_key = prefetched_child_key(early, n.key, board, mv, undo, engine);
    if let Some(st) = board.nnue.as_deref() {
        st.prefetch_pending();
    }
    rep_stack.push(child_key);
    let gives_check = board.is_in_check(board.side_to_move);
    let alpha = p.alpha.load(Relaxed);

    let late_enough = !n.in_check && depth >= engine.search_params.lmr_min_depth && idx >= engine.search_params.lmr_min_move_index;
    let (d, m) = ((depth as usize).min(LMR_MAX_DEPTH - 1), idx.min(LMR_MAX_MOVES - 1));
    let reduction = if quiet && late_enough {
        let history = if k.prune_exempt {
            crate::tunables::lmr_priority_1024()
        } else if crate::tunables::lmr_hist_continuous() != 0 {
            crate::tunables::lmr_hist_offset_1024() + k.coupled_history * crate::tunables::lmr_hist_mul_1024() / HIST_UNIT
        } else if k.quiet_history > 0 || k.quiet_continuation > 0 {
            crate::tunables::lmr_priority_1024()
        } else {
            0
        };
        let late = LateQuiet {
            extra: depth >= engine.search_params.lmr_extra_depth && idx >= engine.search_params.lmr_extra_move_index,
            gives_check,
            history,
            cut_node,
            pv_node: n.pv_node,
            was_pv: n.tt_pv && !n.pv_node,
            improving: n.improving,
            near_alpha: !gives_check && -engine.eval_cache.eval(board, child_key) > alpha - crate::tunables::lmr_child_eval_margin(),
        };
        whole_plies(late.reduction(engine.lmr_table[d][m] + crate::tunables::lmr_full_1024() * n.full / FULL_SPAN, depth, &engine.search_params), depth)
    } else if !quiet
        && late_enough
        && crate::tunables::lmr_capture_1024() > 0
        && (k.stage == Stage::BadCapture || (crate::tunables::lmr_capture_bad_only() == 0 && k.stage == Stage::GoodCapture))
    {
        let mut r = engine.lmr_table[d][m] * crate::tunables::lmr_capture_1024() / crate::tunables::LMR_ONE;
        if gives_check {
            r -= crate::tunables::lmr_check_1024();
        }
        if cut_node {
            r += engine.search_params.lmr_cut_node_1024;
        }
        whole_plies(r, depth)
    } else {
        0
    };
    let reduced = reduction > 0;
    let mut go = |depth: i32, alpha: i32, beta: i32, cut_node: bool, search: &mut Search| {
        -negamax(board, depth, -beta, -alpha, ply + 1, search, engine, rep_stack, child_key, Some(mv), true, Some(gives_check), cut_node)
    };
    let mut score = go((depth - 1 - reduction).max(0), alpha, alpha + 1, reduced || !cut_node, search);
    let mut alpha = p.alpha.load(Relaxed).max(alpha);
    if reduced && score > alpha && !search.stop {
        score = go(depth - 1, alpha, alpha + 1, !cut_node, search);
        alpha = p.alpha.load(Relaxed).max(alpha);
    }
    if score > alpha && score < beta && !search.stop {
        score = go(depth - 1, alpha, beta, false, search);
    }
    rep_stack.pop();
    board.undo_move(mv, undo);
    score
}

/// Searches one root move after the first, as `search_root` does.
fn search_root_move(p: &Point, n: &Node, k: &Pick, board: &mut Board, search: &mut Search, engine: &mut EngineState, rep_stack: &mut Vec<u64>) -> i32 {
    let (depth, beta, mv) = (n.depth, n.beta, k.mv);
    search.seat.root_move = root_node_index(mv);
    let undo = board.make_move(mv);
    let child_key = child_hash(n.key, board, mv, undo, &engine.zobrist);
    rep_stack.push(child_key);
    let reduction = if k.idx >= ROOT_LMR_MIN_INDEX && depth >= ROOT_LMR_MIN_DEPTH { ROOT_LMR_REDUCTION } else { 0 };
    let mut go = |depth: i32, alpha: i32, beta: i32, cut_node: bool, search: &mut Search| {
        -negamax(board, depth, -beta, -alpha, 1, search, engine, rep_stack, child_key, Some(mv), true, None, cut_node)
    };
    let mut alpha = p.alpha.load(Relaxed);
    let mut score = go(depth - 1 - reduction, alpha, alpha + 1, true, search);
    alpha = p.alpha.load(Relaxed).max(alpha);
    if reduction > 0 && score > alpha && !search.stop {
        score = go(depth - 1, alpha, alpha + 1, true, search);
        alpha = p.alpha.load(Relaxed).max(alpha);
    }
    if score > alpha && score < beta && !search.stop {
        score = go(depth - 1, alpha, beta, false, search);
    }
    rep_stack.pop();
    board.undo_move(mv, undo);
    score
}

/// The life of a thread that is not the main one: join, work, look again.
pub(super) fn helper(team: &'static Team, me: usize, board: &mut Board, engine: &mut EngineState, smp: Arc<SmpShared>, restricted_root: bool) {
    let mut search = Search::new(None);
    search.restricted_root = restricted_root;
    search.smp = Some(smp);
    search.seat(team, me);
    let mut since = Instant::now();
    let mut spins = 0u32;
    team.hungry.0.fetch_add(1, Relaxed);
    while !team.stop.load(Relaxed) {
        let t = Instant::now();
        if join_any(team, me, None, true, &mut search, engine, &mut board.nnue) {
            team.counts[me].idle_ns.fetch_add((t - since).as_nanos() as u64, Relaxed);
            since = Instant::now();
            search.stop = false;
            continue;
        }
        spins += 1;
        if spins % 512 == 0 {
            team.check_clock();
        }
        for _ in 0..8 {
            std::hint::spin_loop();
        }
    }
    team.counts[me].idle_ns.fetch_add(since.elapsed().as_nanos() as u64, Relaxed);
    search.flush_nodes();
}
