//! Research only (branch bet-histsum-1231, never for main): move-ordering
//! histories taught by the error of their sum. Shadow tables learn beside
//! today's while the search plays as main; at sampled nodes a forked copy of
//! the process searches the quiet that each table set would try first, so the
//! truth of each pick is known without touching the search. One set can also
//! drive the search (`hist live`).
use super::*;

const M: i32 = HISTORY_MAX;
const NONE: u32 = u32::MAX;
const CONT: usize = 768 * 384;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Every table alone (today's rule).
    Own,
    /// Every table by the error of the sum.
    Joint,
    /// Fixed steps, only while the sum is wrong or right by less than `theta`.
    Margin,
    /// `Joint` with the sum of the previous lesson of the same sign (control).
    Shuffled,
}

struct Arm {
    kind: Kind,
    tables: usize,
    rate: i32,
    theta: i32,
    /// Lists and scores from the sum alone; else today's two lists.
    by_sum: bool,
    main: Vec<i16>,
    c1: Vec<i16>,
    c2: Vec<i16>,
    last: [i32; 2],
    /// Late quiets by their sum, in steps of 256, from -3 M.
    seen: Vec<u32>,
}

/// Table rows of a node: side, threats, the last move, our move before it.
#[derive(Clone, Copy)]
pub(super) struct At {
    side: usize,
    threats: u64,
    r1: u32,
    r2: u32,
}

struct Rec {
    depth: i32,
    cut_node: bool,
    weight: u32,
    /// 0 no quiet cut, else 1 + the number of quiets that failed before it.
    outcome: u32,
    /// Per arm (first: the search itself) the place in `tried`, then the ranks of arm 0.
    pick: Vec<u8>,
    top: Vec<u8>,
    ok: Vec<u8>,
}

pub(crate) struct State {
    arms: Vec<Arm>,
    live: Option<usize>,
    live_t: i32,
    sample: u64,
    quiets: Vec<Move>,
    fresh: bool,
    rows: [u32; MAX_PLY + 2],
    recs: Vec<Rec>,
    late: [u64; 2],
}

static mut STATE: Option<Box<State>> = None;

/// The one search thread's state, or None when the study is off.
#[inline(always)]
fn state() -> Option<&'static mut State> {
    // SAFETY: research build, one search thread; never two references in use.
    unsafe { (*std::ptr::addr_of_mut!(STATE)).as_deref_mut() }
}

impl Arm {
    #[inline(always)]
    fn slots(at: &At, kind: usize, mv: Move) -> (usize, usize) {
        let (tf, tt) = threat_slot(at.threats, mv);
        ((at.side << 2 | tf << 1 | tt) << 12 | (mv.from() as usize) << 6 | mv.to() as usize, kind << 6 | mv.to() as usize)
    }

    #[inline(always)]
    fn read(&self, at: &At, kind: usize, mv: Move) -> [i32; 3] {
        let (i, k) = Self::slots(at, kind, mv);
        let c = |t: &Vec<i16>, r: u32| if r == NONE { 0 } else { t[r as usize * 384 + k] as i32 };
        [self.main[i] as i32, c(&self.c1, at.r1), if self.tables == 3 { c(&self.c2, at.r2) } else { 0 }]
    }

    fn learn(&mut self, at: &At, kind: usize, mv: Move, good: bool, bonus: i32) {
        let (i, k) = Self::slots(at, kind, mv);
        let v = self.read(at, kind, mv);
        let on = [true, at.r1 != NONE, self.tables == 3 && at.r2 != NONE];
        let step = bonus * self.rate / 100;
        let delta = if good { step } else { -step };
        let s: i32 = v.iter().sum();
        // Two tables together reach 2 M, as today; a third shares that range.
        let full = if on[1] || on[2] { 2 * M } else { M };
        let used = if self.kind == Kind::Shuffled { std::mem::replace(&mut self.last[good as usize], s) } else { s };
        for (n, on) in on.into_iter().enumerate() {
            if !on {
                continue;
            }
            let new = match self.kind {
                Kind::Own => v[n] + delta - v[n] * step / M,
                Kind::Joint | Kind::Shuffled => v[n] + delta - used * step / full,
                Kind::Margin => {
                    let right = if good { s } else { -s };
                    if right > self.theta * (full / 100) { v[n] } else { v[n] + delta }
                }
            };
            let e = match n {
                0 => &mut self.main[i],
                1 => &mut self.c1[at.r1 as usize * 384 + k],
                _ => &mut self.c2[at.r2 as usize * 384 + k],
            };
            *e = new.clamp(-M, M) as i16;
        }
    }

    /// Ordering score as `MovePicker::score_quiets`; the flag is its first list.
    #[inline(always)]
    fn score(&self, at: &At, n: &Node, board: &Board, mv: Move) -> (bool, i32) {
        let kind = mover_kind(board, mv);
        let v = self.read(at, kind, mv);
        let s: i32 = v.iter().sum();
        let mut score = s - piece_value(PieceType::Pawn);
        let mut refutation = true;
        if Some(mv) == n.killers[0] {
            score += 30_000;
        } else if Some(mv) == n.counter {
            score += 20_000;
        } else if Some(mv) == n.killers[1] {
            score += 10_000;
        } else {
            refutation = false;
        }
        if mv.is_castle() {
            score += 10;
        }
        score += mv.promotion().map_or(0, piece_value);
        let esc = threat_escape_bonus(board, n.maps, n.threatened, mv, n.escape);
        if self.by_sum {
            let first = refutation | (s > 0);
            (first, score + esc)
        } else {
            let first = refutation | (v[0] > 0) | (v[1] > 0) | (v[2] > 0);
            (first, if first { score } else { score.max(v[0]) } + esc)
        }
    }
}

/// What the ordering needs from the node.
pub(super) struct Node<'a> {
    pub killers: [Option<Move>; 2],
    pub counter: Option<Move>,
    pub maps: &'a ThreatMaps,
    pub threatened: u64,
    pub escape: i32,
}

/// Node entry: remember the move that led here (None after a null move).
#[inline(always)]
pub(super) fn enter(board: &Board, ply: usize, prev: Option<Move>) {
    if let Some(s) = state() {
        s.rows[ply + 1] = cont_row(board, prev).map_or(NONE, |r| r as u32);
    }
}

fn at(s: &State, board: &Board, threats: u64, ply: usize) -> At {
    // Quiescence orders its evasions by the main table alone.
    if ply == usize::MAX {
        return At { side: color_index(board.side_to_move), threats, r1: NONE, r2: NONE };
    }
    At { side: color_index(board.side_to_move), threats, r1: s.rows[ply + 1], r2: s.rows[ply] }
}

/// The quiets about to be scored, in generation order. True: scored here, by the live set.
pub(super) fn score_lists(board: &Board, threats: u64, prev: Option<Move>, ply: usize, n: &Node, quiets: &mut Vec<Move>, first: &mut QuietList, second: &mut QuietList) -> bool {
    let Some(s) = state() else { return false };
    if let Some(l) = s.live {
        let a = at(s, board, threats, ply);
        assert!(a.r1 == cont_row(board, prev).map_or(NONE, |r| r as u32));
        let mut k = [0usize; 2];
        for mv in quiets.drain(..) {
            let (f, score) = s.arms[l].score(&a, n, board, mv);
            if f {
                first.put(k[0], mv, score);
                k[0] += 1;
            } else {
                second.put(k[1], mv, score);
                k[1] += 1;
            }
        }
        first.set_len(k[0]);
        second.set_len(k[1]);
        return true;
    }
    if s.sample > 0 {
        s.quiets.clear();
        s.quiets.extend_from_slice(quiets);
        s.fresh = true;
    }
    false
}

/// The live set's sum decides the smaller reduction, in place of a positive table.
#[inline(always)]
pub(super) fn good_history(board: &Board, threats: u64, ply: usize, mv: Move, today: bool) -> bool {
    let Some(s) = state() else { return today };
    let Some(l) = s.live else { return today };
    let v = s.arms[l].read(&at(s, board, threats, ply), mover_kind(board, mv), mv);
    if s.arms[l].by_sum { v.iter().sum::<i32>() > s.live_t } else { v.iter().any(|&x| x > 0) }
}

/// Count the late quiets that may be reduced, by each set's sum.
#[inline(always)]
pub(super) fn late(board: &Board, threats: u64, ply: usize, mv: Move, today: bool) {
    let Some(s) = state() else { return };
    if s.sample == 0 {
        return;
    }
    s.late[1] += 1;
    s.late[0] += today as u64;
    if s.late[1] % 8 == 0 {
        let a = at(s, board, threats, ply);
        for arm in &mut s.arms {
            let v: i32 = arm.read(&a, mover_kind(board, mv), mv).iter().sum();
            arm.seen[((v + 3 * M) / 256) as usize] += 1;
        }
    }
}

pub(super) fn learn(board: &Board, threats: u64, ply: usize, mv: Move, tried: &[Move], bonus: i32) {
    let Some(s) = state() else { return };
    let a = at(s, board, threats, ply);
    let live = s.live;
    for (i, arm) in s.arms.iter_mut().enumerate() {
        if live.is_some_and(|l| l != i) {
            continue;
        }
        arm.learn(&a, mover_kind(board, mv), mv, true, bonus);
        for &t in tried {
            if t != mv {
                arm.learn(&a, mover_kind(board, t), t, false, bonus);
            }
        }
    }
}

pub(crate) fn each_table(f: impl Fn(&mut i16)) {
    if let Some(s) = state() {
        for a in &mut s.arms {
            a.main.iter_mut().chain(&mut a.c1).chain(&mut a.c2).for_each(&f);
        }
    }
}

extern "C" {
    fn fork() -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn _exit(code: i32) -> !;
}

/// True once per scoring of a node's quiets.
#[inline(always)]
pub(super) fn fresh() -> bool {
    match state() {
        Some(s) if s.fresh => {
            s.fresh = false;
            true
        }
        _ => false,
    }
}

/// `mv` is the first quiet the search is about to try at a null-window node.
/// At a sampled node: which quiet each set would try, and does it cut?
#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn sample(
    board: &mut Board, depth: i32, beta: i32, ply: usize, search: &mut Search, engine: &mut EngineState, rep_stack: &mut Vec<u64>,
    key: u64, cut_node: bool, threats: u64, n: &Node, mv: Move,
) -> Option<usize> {
    let s = state()?;
    // Deeper nodes are rarer and dearer: taken more often, weighted back.
    let every = match depth {
        ..=2 => s.sample,
        3..=5 => (s.sample / 4).max(1),
        _ => (s.sample / 40).max(1),
    };
    let r = (key ^ search.nodes.wrapping_mul(0x9E37_79B9_7F4A_7C15)).wrapping_mul(0xD6E8_FEB8_6659_FD93) >> 20;
    if r % every != 0 {
        return None;
    }
    let a = at(s, board, threats, ply);
    let mut moves = vec![mv];
    let place = |moves: &mut Vec<Move>, m: Move| match moves.iter().position(|&x| x == m) {
        Some(i) => i as u8,
        None => {
            moves.push(m);
            moves.len() as u8 - 1
        }
    };
    let mut pick = vec![0u8];
    let mut top = Vec::new();
    for (k, arm) in s.arms.iter().enumerate() {
        // Stable, so that the first of equals wins, as in the search.
        let mut l: Vec<((bool, i32), Move)> = s.quiets.iter().map(|&m| (arm.score(&a, n, board, m), m)).collect();
        l.sort_by_key(|&(x, _)| std::cmp::Reverse(x));
        pick.push(place(&mut moves, l[0].1));
        if k == 0 && s.recs.len() % 4 == 0 {
            for x in l.iter().take(3) {
                top.push(place(&mut moves, x.1));
            }
        }
    }
    let mut ok = Vec::new();
    for &m in &moves {
        // SAFETY: the child is a copy of this thread alone, searches on without
        // taking locks another thread may hold, and leaves by `_exit`.
        unsafe {
            let pid = fork();
            if pid == 0 {
                *std::ptr::addr_of_mut!(STATE) = None;
                search.node_limit = search.nodes + 300_000;
                search.deadline = None;
                search.stop_on_input_close = false;
                let undo = board.make_move(m);
                let child = child_hash(key, board, m, undo, &engine.zobrist);
                rep_stack.push(child);
                let check = board.is_in_check(board.side_to_move);
                let v = -negamax(board, depth - 1, -beta, 1 - beta, ply + 1, search, engine, rep_stack, child, Some(m), true, Some(check), !cut_node);
                _exit(if search.stop { 2 } else { (v >= beta) as i32 });
            }
            let mut st = 0;
            assert!(pid > 0 && waitpid(pid, &mut st, 0) == pid, "fork");
            ok.push(if st & 0x7f == 0 { (st >> 8 & 0xff) as u8 } else { 9 });
        }
    }
    s.recs.push(Rec { depth, cut_node, weight: every as u32, outcome: 0, pick, top, ok });
    Some(s.recs.len() - 1)
}

#[cold]
pub(super) fn outcome(id: usize, failed: usize) {
    if let Some(s) = state() {
        s.recs[id].outcome = 1 + failed as u32;
    }
}

/// `hist arms KIND,TABLES,RATE,THETA,READ ...` (kind o j m s, read s = sum or t = today),
/// `hist sample N`, `hist live I T`, `hist dump`, `hist off`.
pub(crate) fn command(cmd: &str) {
    let w: Vec<&str> = cmd.split_whitespace().collect();
    // SAFETY: called between searches, by the only thread that uses it.
    let st = unsafe { &mut *std::ptr::addr_of_mut!(STATE) };
    match w[1] {
        "arms" => {
            let arms = w[2..].iter().map(|a| {
                let f: Vec<&str> = a.split(',').collect();
                Arm {
                    kind: match f[0] { "o" => Kind::Own, "j" => Kind::Joint, "m" => Kind::Margin, "s" => Kind::Shuffled, _ => panic!("kind") },
                    tables: f[1].parse().unwrap(),
                    rate: f[2].parse().unwrap(),
                    theta: f[3].parse().unwrap(),
                    by_sum: f[4] == "s",
                    main: vec![0; 32768],
                    c1: vec![0; CONT],
                    c2: vec![0; CONT],
                    last: [0; 2],
                    seen: vec![0; 400],
                }
            }).collect();
            *st = Some(Box::new(State { arms, live: None, live_t: 0, sample: 0, quiets: Vec::new(), fresh: false, rows: [NONE; MAX_PLY + 2], recs: Vec::new(), late: [0; 2] }));
        }
        "off" => *st = None,
        "sample" => st.as_mut().unwrap().sample = w[2].parse().unwrap(),
        "live" => {
            let s = st.as_mut().unwrap();
            (s.live, s.live_t) = (Some(w[2].parse().unwrap()), w[3].parse().unwrap());
        }
        "dump" => {
            let s = st.as_mut().unwrap();
            let j = |v: &[u8]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
            for r in s.recs.drain(..) {
                println!("R {} {} {} {} {} {} {}", r.depth, r.cut_node as u8, r.weight, r.outcome, j(&r.pick), if r.top.is_empty() { "-".into() } else { j(&r.top) }, j(&r.ok));
            }
            println!("L {} {}", s.late[0], s.late[1]);
            for (i, a) in s.arms.iter().enumerate() {
                println!("H {i} {}", a.seen.iter().enumerate().filter(|x| *x.1 > 0).map(|(b, c)| format!("{b}:{c}")).collect::<Vec<_>>().join(" "));
            }
            println!("dumpok");
            flush_stdout();
        }
        _ => println!("info string hist?"),
    }
}
