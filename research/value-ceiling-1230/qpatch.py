"""qpatch.py REPO: adds `qevalf FILE` to an old commit of ours: per FEN the net's static value and its quiescence value (full window, empty tables)."""
import sys, re
R = sys.argv[1]; p = R + '/src/main.rs'; t = open(p).read(); i = t.index('        if cmd.starts_with("selftest") {')
t = t[:i] + '''        if let Some(f) = cmd.strip_prefix("qevalf ") {
            search::qevalf(f.trim(), &mut board, &mut engine);
            continue;
        }
''' + t[i:]; open(p, 'w').write(t)
p = R + '/src/search.rs'; t = open(p).read(); k = t[t.index('pub(crate) fn qsearch_gap('):]; k = re.search(r'quiescence\(board, -INF, INF, &mut search, engine, &mut rep_stack, key, 0(.*?)\);', k).group(1)
open(p, 'a').write('''
pub(crate) fn qevalf(path: &str, board: &mut Board, engine: &mut EngineState) {
    use std::io::Write;
    let mut out = std::io::BufWriter::new(std::io::stdout());
    for l in std::fs::read_to_string(path).unwrap().lines() {
        crate::uci::handle_position(&format!("position fen {l}"), board, engine);
        board.attach_nnue(engine.active_net());
        let key = crate::tt::board_hash(board, &engine.zobrist);
        let v = engine.eval_cache.eval(board, key);
        engine.tt.clear();
        let mut search = Search::new(None);
        let mut rep_stack = vec![key];
        let q = quiescence(board, -INF, INF, &mut search, engine, &mut rep_stack, key, 0%s);
        let _ = writeln!(out, "V {v} {q}");
    }
}
''' % k)
