//! Research only (`--features lab`): dumps positions of a running search with their evals, the search's own
//! results ("free" labels) and small-search labels, for offline fits of an evaluation correction learned in play.
use crate::search::{handle_go, CorrIdx, CorrectionHistory, LAST_SEARCH_SCORE, QUIET_SEARCH};
use crate::tt::Bound;
use crate::*;
use std::cell::RefCell;
use std::io::Write;

pub(crate) const F: usize = 768;

pub(crate) struct Rec {
    pub(crate) board: Board,
    key: u64,
    pub(crate) raw: i32,
    pub(crate) corr: i32,
    frozen: i32,
    pub(crate) y: i32,
    depth: i32,
    bound: u8,
    pub(crate) tactical: bool,
    pub(crate) f: Box<[i8; F]>,
}

#[derive(Default)]
struct Reservoir {
    want: usize,
    seen: u64,
    v: Vec<Rec>,
}

struct Lab {
    rng: u64,
    /// 0: test nodes, 1: nodes for small searches, 2: free labels of depth 2-4, 3: of depth 5 and more.
    r: [Reservoir; 4],
    start_corr: Option<Box<CorrectionHistory>>,
}

thread_local! {
    static LAB: RefCell<Option<Lab>> = const { RefCell::new(None) };
}

fn copy(b: &Board) -> Board {
    Board {
        squares: b.squares,
        side_to_move: b.side_to_move,
        castling: b.castling,
        en_passant: b.en_passant,
        halfmove_clock: b.halfmove_clock,
        fullmove_number: b.fullmove_number,
        white_king_sq: b.white_king_sq,
        black_king_sq: b.black_king_sq,
        eval_acc: b.eval_acc.clone(),
        hce_live: b.hce_live,
        bb: b.bb.clone(),
        nnue: None,
    }
}

fn next(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    s.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

impl Lab {
    /// The slot a new item goes to, if it is kept.
    fn slot(&mut self, k: usize) -> Option<usize> {
        let r = &mut self.r[k];
        r.seen += 1;
        if r.v.len() < r.want {
            return Some(r.v.len());
        }
        let i = next(&mut self.rng) % r.seen;
        ((i as usize) < r.want).then_some(i as usize)
    }
    fn put(&mut self, k: usize, at: usize, rec: Rec) {
        if at == self.r[k].v.len() {
            self.r[k].v.push(rec);
        } else {
            self.r[k].v[at] = rec;
        }
    }
}

fn rec(board: &Board, key: u64, raw: i32, corr: i32, frozen: i32, depth: i32) -> Rec {
    let mut f = Box::new([0i8; F]);
    board.nnue.as_ref().unwrap().lab_features(board.side_to_move, &mut f);
    Rec { board: copy(board), key, raw, corr, frozen, y: 0, depth, bound: 0, tactical: false, f }
}

/// A node whose static eval was just computed.
pub(crate) fn node(board: &Board, key: u64, raw: i32, corr: i32, idx: &CorrIdx, depth: i32) {
    LAB.with(|l| {
        if let Some(l) = l.borrow_mut().as_mut() {
            for k in 0..2 {
                if let Some(at) = l.slot(k) {
                    let frozen = l.start_corr.as_ref().map_or(0, |c| c.lab_apply(idx, raw));
                    l.put(k, at, rec(board, key, raw, corr, frozen, depth));
                }
            }
        }
    });
}

/// A finished node with its result.
pub(crate) fn event(board: &Board, z: &Zobrist, depth: i32, best: i32, tactical: bool, corr: i32, bound: Bound) {
    // Nothing is learned from captures, nor from a bound the eval already satisfies.
    if depth < 2 || tactical || matches!(bound, Bound::Lower if best <= corr) || matches!(bound, Bound::Upper if best >= corr) {
        return;
    }
    LAB.with(|l| {
        if let Some(l) = l.borrow_mut().as_mut() {
            let k = if depth >= 5 { 3 } else { 2 };
            if let Some(at) = l.slot(k) {
                let mut r = rec(board, board_hash(board, z), corr, corr, corr, depth);
                r.y = best;
                r.tactical = tactical;
                r.bound = match bound {
                    Bound::Exact => 0,
                    Bound::Lower => 1,
                    Bound::Upper => 2,
                };
                l.put(k, at, r);
            }
        }
    });
}

/// Record the coming search: how many items of each kind.
pub(crate) fn start(want: [usize; 4]) {
    LAB.with(|l| {
        let r = want.map(|want| Reservoir { want, ..Default::default() });
        *l.borrow_mut() = Some(Lab { rng: 0x9E37_79B9_7F4A_7C15, r, start_corr: None })
    });
}

pub(crate) fn stop() -> Vec<Rec> {
    LAB.with(|l| l.borrow_mut().take()).map_or(vec![], |l| l.r.into_iter().flat_map(|r| r.v).collect())
}

/// Score and "the best move is a capture or promotion" of a small search.
pub(crate) fn label(from: &Board, b: &mut Board, e: &mut EngineState, nodes: u32) -> Option<(i32, bool)> {
    let st = b.nnue.take();
    *b = copy(from);
    b.nnue = st;
    e.position_history.clear();
    let best = handle_go(&format!("go nodes {nodes}"), b, e)?;
    let m = parse_lab_move(b, &best);
    Some((LAST_SEARCH_SCORE.with(|s| s.get()), m.promotion().is_some() || b.squares[m.to() as usize].is_some()))
}

fn engine() -> Box<EngineState> {
    let mut e = Box::new(EngineState::new());
    e.set_hash(64);
    e
}

fn legal(b: &mut Board) -> Vec<Move> {
    let mut v = Vec::new();
    b.generate_legal_moves(false, &mut v);
    v
}

/// `lab BOOK OUT first last nodes moves`
pub(crate) fn handle(cmd: &str) {
    let a: Vec<&str> = cmd.split_whitespace().collect();
    let book = std::fs::read_to_string(a[1]).unwrap();
    let lines: Vec<&str> = book.lines().collect();
    let mut out = std::io::BufWriter::new(std::fs::File::create(a[2]).unwrap());
    let (first, last): (usize, usize) = (a[3].parse().unwrap(), a[4].parse().unwrap());
    let (nodes, moves): (u64, usize) = (a[5].parse().unwrap(), a[6].parse().unwrap());
    QUIET_SEARCH.with(|q| q.set(true));
    let (mut me, mut opp, mut lab) = (engine(), engine(), engine());
    let mut lb = Board::new();
    for g in first..last {
        let mut rng = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(g as u64 + 1) | 1;
        for _ in 0..5 {
            next(&mut rng);
        }
        for e in [&mut me, &mut opp, &mut lab] {
            e.clear_for_new_game();
        }
        let mut b = Board::new();
        b.set_fen(lines[(g * 577 + 131) % lines.len()]);
        let skip = (next(&mut rng) % 30) as usize;
        let mut hist = vec![board_hash(&b, &me.zobrist)];
        let mut own = 0;
        let mut mine = next(&mut rng) & 1 == 0;
        while own < skip + moves {
            if legal(&mut b).is_empty() || b.halfmove_clock >= 60 {
                break;
            }
            let e = if mine { &mut me } else { &mut opp };
            e.position_history = hist.clone();
            let recording = mine && own >= skip;
            if recording {
                LAB.with(|l| {
                    *l.borrow_mut() = Some(Lab {
                        rng: next(&mut rng) | 1,
                        r: [500, 2000, 6000, 3000].map(|want| Reservoir { want, ..Default::default() }),
                        start_corr: Some(Box::new(*e.corr)),
                    })
                });
            }
            let n = if !mine { nodes / 5 } else if recording { nodes } else { nodes / 3 };
            let mv = handle_go(&format!("go nodes {n}"), &mut b, e).unwrap();
            let score = LAST_SEARCH_SCORE.with(|s| s.get());
            if let Some(mut l) = LAB.with(|l| l.borrow_mut().take()) {
                for k in 0..4 {
                    let small = [1000, 300, 0, 0][k];
                    for r in std::mem::take(&mut l.r[k].v) {
                        let mut r = r;
                        if small > 0 {
                            let Some((y, tactical)) = label(&r.board, &mut lb, &mut lab, small) else { continue };
                            (r.y, r.tactical) = (y, tactical);
                        }
                        if r.y.abs() > 1500 || r.raw.abs() > 1500 {
                            continue;
                        }
                        let mut h = Vec::with_capacity(32 + F);
                        h.extend((g as u16).to_le_bytes());
                        h.extend(((own - skip) as u16).to_le_bytes());
                        h.extend([k as u8, r.board.bb.occ_all().count_ones() as u8, r.depth.clamp(-1, 60) as i8 as u8, r.bound, r.tactical as u8, (r.board.side_to_move == Color::White) as u8, 0, 0]);
                        h.extend(r.key.to_le_bytes());
                        for v in [r.raw, r.corr, r.frozen, r.y] {
                            h.extend((v as i16).to_le_bytes());
                        }
                        h.extend([0u8; 4]);
                        h.extend(r.f.iter().map(|&x| x as u8));
                        out.write_all(&h).unwrap();
                    }
                }
            }
            let m = parse_lab_move(&mut b, &mv);
            b.make_move(m);
            hist.push(board_hash(&b, &me.zobrist));
            if mine {
                own += 1;
                if score.abs() > 700 {
                    break;
                }
            }
            mine = !mine;
        }
        out.flush().unwrap();
        eprintln!("game {g}: skipped {skip}, own moves {own}");
    }
}

fn parse_lab_move(b: &mut Board, uci: &str) -> Move {
    legal(b).into_iter().find(|&m| move_to_uci(m) == uci).unwrap()
}
