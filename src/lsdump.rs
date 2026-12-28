// Measurement only (learned-search-1228): included at the end of search.rs.
// LSLOG=<file>: sampled search events with every signal the search has there.
// `lslabel <in> <out.txt> <out.bin>`: a deeper look at each event, and what the net's inside says about it.
struct LsLog { f: std::io::BufWriter<std::fs::File>, rng: u64 }
thread_local! { static LS: std::cell::RefCell<Option<LsLog>> = std::cell::RefCell::new(std::env::var("LSLOG").ok().map(|p| LsLog {
    f: std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(p).unwrap()), rng: 0x1234567887654321 })); }
/// One in `every` events, if logging.
fn ls_pick(every: u64) -> bool {
    LS.with(|l| l.borrow_mut().as_mut().is_some_and(|l| {
        l.rng ^= l.rng << 13; l.rng ^= l.rng >> 7; l.rng ^= l.rng << 17;
        l.rng.wrapping_mul(0x9E3779B97F4A7C15) >> 20 & 0xffffffff < (1u64 << 32) / every
    }))
}
fn ls_line(s: String) {
    use std::io::Write;
    LS.with(|l| if let Some(l) = l.borrow_mut().as_mut() { let _ = writeln!(l.f, "{s}"); })
}
pub(crate) fn ls_flush() {
    use std::io::Write;
    LS.with(|l| if let Some(l) = l.borrow_mut().as_mut() { let _ = l.f.flush(); })
}
fn ls_tt(e: Option<crate::tt::TTEntry>, ply: usize) -> String {
    match e {
        None => "0 0 0 0 0".into(),
        Some(e) => format!("1 {} {} {} {}", score_from_tt(e.score, ply), e.depth, match e.bound { Bound::Upper => 0, Bound::Lower => 1, Bound::Exact => 2 }, e.pv as u8),
    }
}
const LS_EVERY_N: [u64; 11] = [1, 8000, 4000, 2000, 1000, 500, 250, 150, 100, 60, 40];
const LS_EVERY_M: [u64; 11] = [1, 1, 1, 400, 400, 400, 400, 400, 300, 200, 150];
const LS_EVERY_S: [u64; 11] = [1, 1, 1, 100, 60, 60, 60, 50, 30, 20, 15];
fn ls_at(t: &[u64; 11], d: i32) -> u64 { t[d.clamp(0, 10) as usize] }

pub(crate) fn handle_lslabel(cmd: &str, engine: &mut EngineState) {
    use std::io::Write;
    let a: Vec<&str> = cmd.split_whitespace().collect();
    let text = std::fs::read_to_string(a[1]).unwrap();
    let mut out = std::io::BufWriter::new(std::fs::File::create(a[2]).unwrap());
    let mut bin = std::io::BufWriter::new(std::fs::File::create(a[3]).unwrap());
    let deep: i32 = a.get(4).map_or(10, |x| x.parse().unwrap());
    let mut board = Board::new();
    // The net's inside at `board`: bucket, first layer, second layer, 128 random signed sums of the layer's input.
    let mut inside = |board: &Board, bin: &mut std::io::BufWriter<std::fs::File>| -> i32 {
        let v = board.nnue.as_deref().unwrap().evaluate(board.side_to_move, board.bb.pieces.as_flattened().iter().map(|b| b.count_ones()).sum());
        crate::nnue::head::TAP.with(|t| for x in t.borrow().iter() { let _ = bin.write_all(&x.to_le_bytes()); });
        v
    };
    for line in text.lines() {
        // kind line-number depth ... | fen | move
        let mut p = line.split('|');
        let head = p.next().unwrap();
        let h: Vec<&str> = head.split_whitespace().collect();
        let (kind, d, al) = (h[0], h[2].parse::<i32>().unwrap(), h[3].parse::<i32>().unwrap());
        board.set_fen(p.next().unwrap().trim());
        board.attach_nnue(engine.active_net());
        engine.clear_for_new_game();
        let key = board_hash(&board, &engine.zobrist);
        let mut s = Box::new(Search::new(None));
        let mut rep = vec![key];
        crate::nnue::head::TAP_ON.with(|t| t.set(true));
        let e = inside(&board, &mut bin);
        let mv = p.next().map(|m| parse_uci_move(&mut board, m.trim()).unwrap());
        let undo = mv.map(|m| board.make_move(m));
        let chk = board.is_in_check(board.side_to_move);
        let ec = if mv.is_some() { -inside(&board, &mut bin) } else { 0 };
        crate::nnue::head::TAP_ON.with(|t| t.set(false));
        if let (Some(m), Some(u)) = (mv, undo) { board.undo_move(m, u); }
        let _ = write!(out, "{} {e} {ec} {}", head.trim(), chk as u8);
        if kind == "N" {
            let q = quiescence(&mut board, -INF, INF, &mut s, engine, &mut rep, key, 1, None, None);
            let _ = write!(out, " {q}");
            for dd in 1..=deep {
                let v = negamax(&mut board, dd, -INF, INF, 1, &mut s, engine, &mut rep, key, None, true, None, false);
                if dd == 2 || dd == 4 || dd == 6 || dd >= 8 { let _ = write!(out, " {v}"); }
            }
        } else if kind == "M" {
            let m = mv.unwrap();
            let r = h[4].parse::<i32>().unwrap();
            let u = board.make_move(m);
            let ck = child_hash(key, &board, m, u, &engine.zobrist);
            rep.push(ck);
            let mut z = |x: i32, dd: i32, s: &mut Search, engine: &mut EngineState| -negamax(&mut board, dd, -x - 1, -x, 2, s, engine, &mut rep, ck, Some(m), true, None, true);
            for dd in 1..=(d - 1 - r) { z(al, dd, &mut s, engine); }
            let red = z(al, d - 1 - r, &mut s, engine);
            let n0 = s.nodes;
            let f = z(al, d - 1, &mut s, engine);
            let n1 = s.nodes;
            let f50 = z(al + 49, d - 1, &mut s, engine) >= al + 50;
            z(al, d, &mut s, engine);
            let g = z(al, d + 1, &mut s, engine);
            z(al + 49, d, &mut s, engine);
            let g50 = z(al + 49, d + 1, &mut s, engine) >= al + 50;
            rep.pop();
            board.undo_move(m, u);
            let _ = write!(out, " {red} {} {} {} {} {}", (f > al) as u8, f50 as u8, (g > al) as u8, g50 as u8, n1 - n0);
        } else {
            let m = mv.unwrap();
            for dd in 1..=d { negamax(&mut board, dd, -INF, INF, 1, &mut s, engine, &mut rep, key, None, true, None, false); }
            let u = board.make_move(m);
            let ck = child_hash(key, &board, m, u, &engine.zobrist);
            rep.push(ck);
            let v = -negamax(&mut board, d - 1, -INF, INF, 2, &mut s, engine, &mut rep, ck, Some(m), true, None, false);
            rep.pop();
            board.undo_move(m, u);
            let sb = v - crate::tunables::se_margin_per_depth_16() * d / 16;
            s.excluded[1] = Some(m);
            let n0 = s.nodes;
            let half = negamax(&mut board, (d - crate::tunables::se_verify_depth_offset()) / 2, sb - 1, sb, 1, &mut s, engine, &mut rep, key, None, false, None, false);
            let n1 = s.nodes;
            let full = negamax(&mut board, d - 1, sb - 1, sb, 1, &mut s, engine, &mut rep, key, None, false, None, false);
            s.excluded[1] = None;
            let _ = write!(out, " {v} {} {} {}", (half < sb) as u8, (full < sb) as u8, n1 - n0);
        }
        let _ = writeln!(out);
    }
    let _ = (out.flush(), bin.flush());
    println!("lslabel done");
}
/// Step 1b: samples a node with chance LS_AGE[depth] / nodes so far, so every doubling of the search gives as many.
const LS_AGE: [u64; 11] = [1, 6, 8, 12, 20, 40, 80, 150, 200, 300, 300];
fn ls_by_age() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var("LSSTAT").is_ok());
    *ON
}
