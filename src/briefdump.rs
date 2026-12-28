// Measurement only (briefing-1228): included at the end of search.rs.
// `brsample <cap>` starts a uniform sample of the nodes whose static eval the next search uses;
// `brdump <file> <root id>` writes it; `brlabel <in> <out> <bin> <nodes>` gives each position a deep value.
struct BrRow { seen: u64, raw: i32, corr: i32, refined: i32, ply: usize, depth: i32, exch: i32, k: [u64; 3], key: u64, fen: String }
struct BrLog { cap: usize, n: u64, rng: u64, rows: Vec<BrRow> }
thread_local! {
    static BR_ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static BR: std::cell::RefCell<BrLog> = const { std::cell::RefCell::new(BrLog { cap: 0, n: 0, rng: 0x1234567887654321, rows: Vec::new() }) };
}
#[cold]
#[inline(never)]
fn br_take(board: &Board, raw: i32, corr: i32, refined: i32, ply: usize, depth: i32, rep: &[u64], key: u64, nodes: u64) {
    BR.with(|l| {
        let l = &mut *l.borrow_mut();
        l.n += 1;
        l.rng ^= l.rng << 13; l.rng ^= l.rng >> 7; l.rng ^= l.rng << 17;
        let at = if l.rows.len() < l.cap { l.rows.len() } else { (l.rng % l.n) as usize };
        if at >= l.cap { return; }
        let r0 = rep.len() - 1 - ply.min(rep.len() - 1);
        let k = [1, 2, 3].map(|j| if j <= ply { rep.get(r0 + j).copied().unwrap_or(key) } else { key });
        let men = board.bb.pieces.as_flattened().iter().map(|b| b.count_ones() as i32).sum();
        let row = BrRow { seen: nodes, raw, corr, refined, ply, depth, exch: men, k, key, fen: crate::tune::board_to_fen(board) };
        if at == l.rows.len() { l.rows.push(row) } else { l.rows[at] = row }
    })
}
pub(crate) fn br_cmd(cmd: &str) {
    use std::io::Write;
    let a: Vec<&str> = cmd.split_whitespace().collect();
    BR.with(|l| {
        let l = &mut *l.borrow_mut();
        if a[0] == "brsample" {
            l.cap = a[1].parse().unwrap(); l.n = 0; l.rows.clear();
            BR_ON.with(|o| o.set(true));
            return;
        }
        BR_ON.with(|o| o.set(false));
        let mut f = std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(a[1]).unwrap());
        let mut done = std::collections::HashSet::new();
        for r in &l.rows {
            if done.insert(r.key) {
                let _ = writeln!(f, "{} {} {} {} {} {} {} {} {} {} {} {} {}|{}", a[2], l.n, r.seen, r.raw, r.corr, r.refined, r.ply, r.depth, r.exch, r.k[0], r.k[1], r.k[2], r.key, r.fen);
            }
        }
    });
    println!("brdump done");
}
pub(crate) fn br_label(cmd: &str, engine: &mut EngineState) {
    use std::io::Write;
    let a: Vec<&str> = cmd.split_whitespace().collect();
    let text = std::fs::read_to_string(a[1]).unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create(a[2]).unwrap());
    let mut bin = std::io::BufWriter::new(std::fs::File::create(a[3]).unwrap());
    let want: u64 = a[4].parse().unwrap();
    let mut board = Board::new();
    for line in text.lines() {
        board.set_fen(line.rsplit('|').next().unwrap().trim());
        board.attach_nnue(engine.active_net());
        engine.clear_for_new_game();
        let key = board_hash(&board, &engine.zobrist);
        let mut s = Box::new(Search::new(None));
        let mut rep = vec![key];
        crate::nnue::head::TAP_ON.with(|t| t.set(true));
        let e = board.nnue.as_deref().unwrap().evaluate(board.side_to_move, board.bb.pieces.as_flattened().iter().map(|b| b.count_ones()).sum());
        crate::nnue::head::TAP_ON.with(|t| t.set(false));
        crate::nnue::head::TAP.with(|t| for x in t.borrow().iter().take(49) { let _ = bin.write_all(&x.to_le_bytes()); });
        let e = scale_static_eval(&board, e / crate::eval::NNUE_EVAL_DIV, &engine.search_params);
        let q = quiescence(&mut board, -INF, INF, &mut s, engine, &mut rep, key, 1, None, None);
        let (mut v, mut d, mut early, mut turns, mut last) = (q, 0, q, 0, None);
        while s.nodes < want && d < 40 {
            d += 1;
            v = negamax(&mut board, d, -INF, INF, 1, &mut s, engine, &mut rep, key, None, true, None, false);
            if s.nodes < want / 8 { early = v; }
            let b = engine.tt.probe(key).and_then(|x| x.best);
            if d > 1 && b != last { turns += 1; }
            last = b;
        }
        let cap = last.is_some_and(|m| m.promotion().is_some() || is_capture_move(&board, m));
        let _ = writeln!(out, "{e} {q} {early} {v} {d} {} {turns}", cap as u8);
    }
    let _ = (out.flush(), bin.flush());
    println!("brlabel done");
}
