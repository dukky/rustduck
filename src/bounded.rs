//! Measurement only (never merged): what a certificate "the full score is within R of a cheap one" could save.
//! `bounded POSITIONS NODES OUT VALFENS` searches as usual and keeps, beside the real relation sums, one shadow state a
//! scheme that is brought up to date only where that scheme needs the full score. See docs/bounded-nnue-price-2027-01-01.md.
#![allow(static_mut_refs)]
use crate::nnue::NnueState;
use crate::rel::{Extra, Rows, State, COLS};
use crate::{Board, Color, EngineState};

pub(crate) static mut ON: bool = false;
/// Rules a scheme may settle without the full score.
pub(crate) const SP: u32 = 1;
pub(crate) const RFP: u32 = 2;
pub(crate) const LOOK: u32 = 4;
const RS: [i32; 6] = [0, 10, 25, 50, 100, 200];

#[derive(Clone, Copy, Default)]
struct Ply {
    related: bool,
    known: Option<usize>,
    strangers: u8,
}

struct Shadow {
    rules: u32,
    r: i32,
    state: State,
    ply: Vec<Ply>,
    /// full evaluations, cheap ones done (again) because the full one was never made, updates, of them for more
    full: u64,
    again: u64,
    updates: u64,
    more: u64,
}

static mut SH: Vec<Shadow> = Vec::new();
/// By place in the evaluation cache: the schemes that know the value there.
static mut KNOW: Vec<u32> = Vec::new();
static mut MISS: bool = false;
static mut BASE: Option<(i32, i32)> = None;
static mut LOG: Vec<u8> = Vec::new();
/// misses and cuts by kind of node: 0 look, 1 quiescence, 2 negamax where the rule applies, 3 negamax elsewhere, 4 root
static mut SEEN: [[u64; 2]; 5] = [[0; 2]; 5];
static mut MEAN: Vec<[Extra; 2]> = Vec::new();

#[inline(always)]
pub(crate) fn on() -> bool {
    unsafe { ON }
}

fn place(key: u64) -> usize {
    key as usize & ((1 << 22) - 1)
}

/// A real miss of the evaluation cache, value worked out.
pub(crate) fn missed(board: &Board, key: u64, full: i32) {
    unsafe {
        KNOW[place(key)] = 0;
        MISS = true;
        let st = board.nnue.as_ref().unwrap();
        BASE = (key >> 40 & 7 == 0).then(|| (full, base(board, st)));
    }
}

fn base(board: &Board, st: &NnueState) -> i32 {
    let pieces = board.bb.occ_all().count_ones();
    let m = unsafe { &MEAN[crate::nnue::bucket(pieces)] };
    let r = if board.side_to_move == Color::White { [m[0], m[1]] } else { [m[1], m[0]] };
    st.with_sums(board, &r) / crate::eval::NNUE_EVAL_DIV
}

impl Shadow {
    fn update(&mut self, mirrors: [bool; 2], rows: &Rows, board: &Board, top: usize) {
        let known = self.ply[top].known;
        self.state.update(rows, &board.bb, &board.squares, top, known, mirrors);
        self.ply[top].related = true;
        self.updates += 1;
    }
}

/// The value of `board` is wanted at a node of `kind`; `rule` may end the node. `settled(r)`: whether a radius of `r`
/// is enough to say so. `slack`: how far the score is beyond the bound.
pub(crate) fn wanted(board: &Board, key: u64, kind: usize, rule: u32, slack: i32, settled: impl Fn(i32) -> bool) {
    unsafe {
        let real = std::mem::take(&mut MISS);
        if real {
            let cut = rule != 0 && settled(0);
            SEEN[kind][0] += 1;
            SEEN[kind][1] += cut as u64;
            if let Some((full, base)) = BASE.take() {
                let c = |x: i32| (x.clamp(-32000, 32000) as i16).to_le_bytes();
                LOG.extend([kind as u8, cut as u8, board.bb.occ_all().count_ones() as u8, board.halfmove_clock.min(100) as u8]);
                LOG.extend(c(full));
                LOG.extend(c(base));
                LOG.extend(c(slack));
            }
        }
        let know = &mut KNOW[place(key)];
        let st = board.nnue.as_deref().unwrap();
        let rows = st.rows().unwrap();
        let top = st.top();
        for (i, s) in SH.iter_mut().enumerate() {
            if *know >> i & 1 != 0 {
                continue;
            }
            s.again += !real as u64;
            if s.rules & rule != 0 && settled(s.r) {
                continue;
            }
            *know |= 1 << i;
            s.full += 1;
            if !s.ply[top].related {
                s.update(st.mirrors(), rows, board, top);
                if top > 0 && s.ply[top].known != Some(top - 1) {
                    let b = &mut s.ply[top - 1].strangers;
                    *b = b.saturating_add(1);
                }
            }
        }
    }
}

/// Before a move is made from `board`, at ply `top`.
pub(crate) fn push(rows: &Rows, mirrors: [bool; 2], board: &Board, top: usize) {
    unsafe {
        for s in &mut SH {
            if s.ply[top].strangers >= 2 {
                s.ply[top].strangers = 0;
                if !s.ply[top].related {
                    s.update(mirrors, rows, board, top);
                    s.more += 1;
                }
            }
            let p = s.ply[top];
            s.ply[top + 1] = Ply { related: false, known: if p.related { Some(top) } else { p.known }, strangers: 0 };
        }
    }
}

pub(crate) fn reset() {
    unsafe { SH.iter_mut().for_each(|s| s.ply[0].related = false) }
}

pub(crate) fn run(cmd: &str, board: &mut Board, engine: &mut EngineState) {
    let a: Vec<&str> = cmd.split_whitespace().collect();
    let (positions, nodes, out, val) = (a[1], a[2], a[3], a[4]);
    let read = |f: &str| std::fs::read_to_string(f).unwrap().lines().map(String::from).collect::<Vec<_>>();
    engine.own_book = false;
    engine.threads = 1;
    engine.set_hash(16);
    crate::uci::handle_position("position startpos", board, engine);
    board.attach_nnue(engine.active_net());
    // Mean sums by output bucket, side to move first, from the first half of the held-out positions.
    let fens = read(val);
    let n = crate::nnue::BUCKETS;
    let mut sum = vec![[[0i64; COLS]; 2]; n];
    let mut count = vec![0i64; n];
    for f in &fens[..fens.len() / 2] {
        board.set_fen(f);
        let st = board.nnue.as_deref().unwrap();
        st.evaluate_board(board);
        let b = crate::nnue::bucket(board.bb.occ_all().count_ones());
        let s = st.sums_now();
        let us = board.side_to_move as usize;
        count[b] += 1;
        for p in 0..2 {
            (0..COLS).for_each(|c| sum[b][p][c] += s[p ^ us].0[c] as i64);
        }
    }
    unsafe {
        MEAN = (0..n).map(|b| [0, 1].map(|p| Extra(std::array::from_fn(|c| (sum[b][p][c] as f64 / count[b].max(1) as f64).round() as i16)))).collect();
    }
    let mut v = Vec::new();
    for f in &fens {
        board.set_fen(f);
        let st = board.nnue.as_deref().unwrap();
        let (full, none) = (st.evaluate_board(board), st.with_sums(board, &[Extra::ZERO; 2]));
        for x in [full, none, base(board, st) * crate::eval::NNUE_EVAL_DIV] {
            v.extend(x.to_le_bytes());
        }
    }
    std::fs::write(format!("{out}.val"), v).unwrap();
    unsafe {
        KNOW = vec![0; 1 << 22];
        let mut schemes = vec![(0, 0)];
        for rules in [SP | RFP, SP, RFP, SP | RFP | LOOK] {
            schemes.extend(RS.map(|r| (rules, r)));
        }
        SH = schemes
            .into_iter()
            .map(|(rules, r)| Shadow { rules, r, state: State::counting(), ply: vec![Ply::default(); 1024], full: 0, again: 0, updates: 0, more: 0 })
            .collect();
    }
    let (mut total, mut per) = (0, String::new());
    for f in read(positions) {
        engine.clear_for_new_game();
        unsafe { ON = true };
        crate::uci::handle_position(&format!("position fen {f}"), board, engine);
        crate::search::handle_go(&format!("go nodes {nodes}"), board, engine);
        unsafe { ON = false };
        total += engine.last_search_nodes;
        // Running totals after each position: evaluations, updates and rows by scheme.
        unsafe {
            per += &SH.iter().map(|s| format!("{} {} {}", s.full, s.updates, s.state.count[1])).collect::<Vec<_>>().join("\t");
        }
        per.push('\n');
    }
    unsafe {
        let mut t = format!("nodes\t{total}\nseen\t{SEEN:?}\n");
        let real = crate::rel::REAL;
        t += &format!("real\tupdates {}\trows {}\trebuilt {}\n", real[0], real[1], real[2]);
        t += "rules\tR\tfull\tagain\tupdates\tmore\trows\trebuilt_sides\n";
        for s in &SH {
            t += &format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", s.rules, s.r, s.full, s.again, s.updates, s.more, s.state.count[1], s.state.count[2]);
        }
        std::fs::write(format!("{out}.tsv"), &t).unwrap();
        std::fs::write(format!("{out}.pos"), &per).unwrap();
        std::fs::write(format!("{out}.log"), &LOG).unwrap();
        println!("{t}");
    }
}
