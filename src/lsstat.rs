// Measurement only (learned-search-1228, step 1b): what this search has seen so far, updated when a node is
// finished and read when a node is entered (before anything is searched there).
#[derive(Clone, Copy, Default)]
struct LsMean { n: f32, m: f32, v: f32, hi: f32 }
impl LsMean {
    /// Mean, variance and share of fail highs; a plain mean for the first 1/`slow` events, then an exponential one.
    fn add(&mut self, x: f32, hi: bool, slow: f32) {
        self.n += 1.0;
        let a = (1.0 / self.n).max(slow);
        let d = x - self.m;
        self.m += a * d;
        self.v += a * (d * d * (1.0 - a) - self.v);
        self.hi += a * (hi as u8 as f32 - self.hi);
    }
}
struct LsStat {
    on: bool,
    all: [LsMean; 2], ply: Vec<[LsMean; 2]>, last: Vec<LsMean>, path: Vec<(u64, LsMean)>, mat: Vec<LsMean>, kings: Vec<LsMean>,
    w: [Vec<f32>; 2],
    quiet: Vec<LsMean>, from: Vec<LsMean>, cap: Vec<LsMean>, victim: Vec<LsMean>,
    root: Vec<(i32, i32, Option<Move>)>, root_static: f32,
}
// The finished tables of the previous game's search: read at the same node they give the control.
thread_local! { static OLD: std::cell::RefCell<Option<Box<LsStat>>> = const { std::cell::RefCell::new(None) }; }
thread_local! { static ST: std::cell::RefCell<Option<Box<LsStat>>> = const { std::cell::RefCell::new(None) }; }
pub(crate) fn ls_reset() {
    if std::env::var("LSSTAT").is_ok() {
        let z = |n: usize| vec![LsMean::default(); n];
        OLD.with(|o| *o.borrow_mut() = ST.with(|s| s.borrow_mut().take()).filter(|s| !s.root.is_empty()));
        ST.with(|s| *s.borrow_mut() = Some(Box::new(LsStat { on: true, all: Default::default(), ply: vec![Default::default(); 256], last: z(2 * 768), path: vec![(0, LsMean::default()); 1 << 20], mat: z(1 << 14), kings: z(8192),
            w: [vec![0.0; 769], vec![0.0; 769]], quiet: z(768), from: z(768), cap: z(12 * 6 * 64), victim: z(768), root: vec![], root_static: 0.0 })));
    }
}
fn ls_root(depth: i32, score: i32, best: Option<Move>) {
    ST.with(|s| if let Some(s) = s.borrow_mut().as_mut() { s.root.push((depth, score, best)); })
}
/// Piece-square features as the side to move sees them, and the sum of a weight vector over them.
fn ls_feats(board: &Board) -> Vec<usize> {
    let c = color_index(board.side_to_move);
    let flip = if board.side_to_move == Color::White { 0 } else { 56 };
    let mut f = vec![768];
    for (rel, side) in [(0, c), (1, 1 - c)] {
        for k in 0..6 {
            let mut b = board.bb.pieces[side][k];
            while b != 0 { f.push(rel * 384 + k * 64 + (b.trailing_zeros() as usize ^ flip)); b &= b - 1; }
        }
    }
    f
}
fn ls_mat(board: &Board) -> usize {
    let mut h = 0u64;
    let c = color_index(board.side_to_move);
    for side in [c, 1 - c] { for k in 0..5 { h = h * 11 + board.bb.pieces[side][k].count_ones() as u64; } }
    (h.wrapping_mul(0x9E3779B97F4A7C15) >> 50) as usize
}
fn ls_kings(board: &Board) -> usize {
    let c = color_index(board.side_to_move);
    c * 4096 + board.bb.pieces[c][5].trailing_zeros() as usize * 64 + board.bb.pieces[1 - c][5].trailing_zeros() as usize
}
fn ls_pc(board: &Board, sq: u8) -> Option<usize> { board.squares[sq as usize].map(|p| crate::tt::piece_index(p)) }
fn ls_capidx(board: &Board, mv: Move) -> Option<usize> {
    Some(ls_pc(board, mv.from())? * 384 + (ls_pc(board, mv.to())? % 6) * 64 + mv.to() as usize)
}
fn ls_last(board: &Board, prev: Option<Move>) -> Option<usize> {
    prev.and_then(|m| ls_pc(board, m.to()).map(|p| p * 64 + m.to() as usize))
}
const LS_BACK: [usize; 4] = [1, 2, 3, 5];

#[allow(clippy::too_many_arguments)]
fn ls_finish(board: &Board, scaled: i32, best: i32, best_move: Option<Move>, bound: Bound, depth: i32, ply: usize, prev: Option<Move>, rep: &[u64], quiets: &[Move], caps: &[Move]) {
    ST.with(|s| {
        let mut g = s.borrow_mut();
        let Some(s) = g.as_mut() else { return };
        if !s.on || best.abs() >= 2000 { return; }
        let hi = matches!(bound, Bound::Lower);
        // Moves: worked (raised alpha to a cut) or failed.
        for (l, ok) in [(quiets, false), (caps, false), (best_move.as_slice(), true)] {
            for &m in l {
                if (ok && bound == Bound::Upper) || (!ok && Some(m) == best_move && bound != Bound::Upper) { continue; }
                let x = ok as u8 as f32;
                if let Some(p) = ls_pc(board, m.from()) {
                    s.from[p * 64 + m.from() as usize].add(x, false, 0.002);
                    if let Some(i) = ls_capidx(board, m) {
                        s.cap[i].add(x, false, 0.005);
                        s.victim[ls_pc(board, m.to()).unwrap() * 64 + m.to() as usize].add(x, false, 0.002);
                    } else {
                        s.quiet[p * 64 + m.to() as usize].add(x, false, 0.005);
                    }
                }
            }
        }
        if (bound == Bound::Lower && best <= scaled) || (bound == Bound::Upper && best >= scaled) { return; }
        let r = (best - scaled).clamp(-300, 300) as f32;
        let c = color_index(board.side_to_move);
        let white = if c == 0 { r } else { -r };
        s.all[c].add(r, hi, 0.0005);
        s.ply[ply.min(255)][c].add(r, hi, 0.002);
        for b in LS_BACK {
            if rep.len() > b {
                let k = rep[rep.len() - 1 - b];
                let e = &mut s.path[(k >> 44) as usize];
                if e.0 != k { *e = (k, LsMean::default()); }
                e.1.add(white, hi == (c == 0), 0.01);
            }
        }
        s.mat[ls_mat(board)].add(r, hi, 0.005);
        s.kings[ls_kings(board)].add(r, hi, 0.005);
        if best_move.is_some_and(|m| m.promotion().is_some() || is_capture_move(board, m)) { return; }
        if let Some(i) = ls_last(board, prev) {
            s.last[c * 768 + i].add(r, hi, 0.01);
        }
        let f = ls_feats(board);
        for (w, lr) in s.w.iter_mut().zip([0.03f32, 0.003]) {
            let e = r - f.iter().map(|&i| w[i]).sum::<f32>();
            let step = lr * e * depth.min(8) as f32 / 8.0 / (f.len() as f32).sqrt();
            for &i in &f { w[i] += step; }
        }
    })
}
/// The numbers known on arrival, from the side to move's view.
fn ls_known(board: &mut Board, engine: &EngineState, ci: &CorrIdx, scaled: i32, ply: usize, prev: Option<Move>, rep: &[u64]) -> String {
    use std::fmt::Write;
    let mut o = String::new();
    let mut lists: [Vec<Move>; 4] = Default::default();
    let (side, ep) = (board.side_to_move, board.en_passant);
    let mut hang = [false; 2];
    for v in 0..2 {
        if v == 1 { board.side_to_move = side.opposite(); board.en_passant = None; }
        let mut l = Vec::new();
        board.generate_legal_moves(false, &mut l);
        for m in l {
            if is_capture_move(board, m) { hang[v] |= see_ge(board, m, 100); lists[2 * v].push(m) } else { lists[2 * v + 1].push(m) }
        }
    }
    board.side_to_move = side;
    board.en_passant = ep;
    // Today's correction, entry by entry, and plain hand signals.
    let t = &engine.corr.tables[ci.stm];
    let _ = write!(o, "{scaled} {}", engine.corr.correction(ci));
    for k in 0..CK_COUNT { let _ = write!(o, " {}", t[k][ci.slots[k] as usize]); }
    let _ = write!(o, " {} {} {} {} {}", ci.cont.map_or(0, |i| engine.corr.cont[ci.stm][i as usize]), hang[0] as u8, hang[1] as u8, lists[0].len(), lists[2].len());
    for table in [&ST, &OLD] { table.with(|s| {
        let g = s.borrow();
        let Some(s) = g.as_ref() else { for _ in 0..62 { o.push_str(" 0"); } return };
        let c = color_index(side);
        let sg = if c == 0 { 1.0 } else { -1.0 };
        let mut put = |e: LsMean, sg: f32| { let _ = write!(o, " {:.0} {:.1} {:.1} {:.3}", e.n, e.m * sg, e.v.max(0.0).sqrt(), if sg > 0.0 { e.hi } else { 1.0 - e.hi }); };
        put(s.all[c], 1.0); put(s.all[1 - c], 1.0); put(s.ply[ply.min(255)][c], 1.0);
        put(ls_last(board, prev).map_or(LsMean::default(), |i| s.last[c * 768 + i]), 1.0);
        put(s.mat[ls_mat(board)], 1.0); put(s.kings[ls_kings(board)], 1.0);
        for b in LS_BACK {
            let k = if rep.len() > b { rep[rep.len() - 1 - b] } else { 0 };
            let e = s.path[(k >> 44) as usize];
            put(if k != 0 && e.0 == k { e.1 } else { LsMean::default() }, sg);
        }
        let f = ls_feats(board);
        for w in &s.w { let _ = write!(o, " {:.1}", f.iter().map(|&i| w[i]).sum::<f32>()); }
        // How often moves like the ones possible now have worked so far: best and mean, for both sides.
        for v in 0..2 {
            for (q, tab) in [(0, &s.cap), (1, &s.quiet)] {
                let r: Vec<f32> = lists[2 * v + q].iter().filter_map(|&m| if q == 0 { ls_capidx(board, m) } else { ls_pc(board, m.from()).map(|p| p * 64 + m.to() as usize) }).map(|i| tab[i]).filter(|e| e.n >= 4.0).map(|e| e.m).collect();
                let _ = write!(o, " {:.3} {:.3}", r.iter().cloned().fold(0.0, f32::max), r.iter().sum::<f32>() / (r.len() as f32).max(1.0));
            }
            let cc = if v == 0 { c } else { 1 - c };
            let (mut a, mut b, mut bmax) = (0.0f32, 0.0f32, 0.0f32);
            for sq in 0..64u8 {
                if let (Some(i), Some(p)) = (ls_pc(board, sq), board.squares[sq as usize]) {
                    if color_index(p.color) == cc { a += s.from[i * 64 + sq as usize].m; let x = s.victim[i * 64 + sq as usize].m; b += x; bmax = bmax.max(x); }
                }
            }
            let _ = write!(o, " {a:.3} {b:.3} {bmax:.3}");
        }
        // The root so far: its value, its error, the last changes and how often its best move changed.
        let rs = if ply % 2 == 0 { 1.0 } else { -1.0 };
        let v = |back: usize| if s.root.len() > back { s.root[s.root.len() - 1 - back].1 as f32 } else { s.root_static };
        let changes = s.root.windows(2).filter(|w| w[0].2 != w[1].2).count();
        let _ = write!(o, " {:.0} {:.0} {:.0} {:.0} {} {}", rs * v(0), rs * (v(0) - s.root_static), rs * (v(0) - v(1)), rs * (v(0) - v(3)), changes, s.root.len());
    }); }
    o
}
fn ls_root_static(v: i32) { ST.with(|s| if let Some(s) = s.borrow_mut().as_mut() { if s.root_static == 0.0 { s.root_static = v as f32; } }) }
