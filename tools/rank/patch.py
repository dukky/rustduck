import sys
R=sys.argv[1]
p=R+'/src/main.rs'; t=open(p).read()
i=t.index('        if cmd.starts_with("selftest") {')
t=t[:i]+'''        if let Some(f) = cmd.strip_prefix("childq ") {
            search::childq(f.trim(), &mut board, &mut engine);
            continue;
        }
        if let Some(f) = cmd.strip_prefix("evalf ") {
            search::evalf(f.trim(), &mut board, &mut engine);
            continue;
        }
'''+t[i:]
open(p,'w').write(t)
open(R+'/src/search.rs','a').write('''
pub(crate) fn childq(path: &str, board: &mut Board, engine: &mut EngineState) {
    use std::io::Write;
    let text = std::fs::read_to_string(path).unwrap();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for l in text.lines() {
        let mut p = l.split('|');
        let (id, pos, mvs) = (p.next().unwrap(), p.next().unwrap(), p.next().unwrap());
        crate::uci::handle_position(&format!("position {pos}"), board, engine);
        board.attach_nnue(engine.active_net());
        let _ = write!(out, "Q {id}");
        for m in mvs.split_whitespace() {
            let m = m.split(':').next().unwrap();
            let mv = crate::movegen::parse_uci_move(board, m).unwrap();
            let undo = board.make_move(mv);
            engine.tt.clear();
            let key = crate::tt::board_hash(board, &engine.zobrist);
            let mut search = Search::new(None);
            let mut rs = vec![key];
            let q = quiescence(board, -INF, INF, &mut search, engine, &mut rs, key, 0, None, None);
            board.undo_move(mv, undo);
            let _ = write!(out, " {}", -q);
        }
        let _ = writeln!(out);
    }
}
pub(crate) fn evalf(path: &str, board: &mut Board, engine: &mut EngineState) {
    use std::io::Write;
    let text = std::fs::read_to_string(path).unwrap();
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for l in text.lines() {
        crate::uci::handle_position(&format!("position fen {l}"), board, engine);
        board.attach_nnue(engine.active_net());
        let key = crate::tt::board_hash(board, &engine.zobrist);
        let _ = writeln!(out, "V {}", engine.eval_cache.eval(board, key));
    }
}
''')
