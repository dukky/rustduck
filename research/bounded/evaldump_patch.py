s=open('src/main.rs').read()
a='        if cmd.starts_with("bench") {'
s=s.replace(a,'''        if let Some(f) = cmd.strip_prefix("evaldump ") {
            uci::handle_position("position startpos", &mut board, &mut engine);
            let (i, o) = f.split_once(' ').unwrap();
            let mut v = Vec::new();
            for l in std::fs::read_to_string(i).unwrap().lines() {
                board.set_fen(l);
                v.extend(board.nnue.as_ref().unwrap().evaluate(board.side_to_move, board.bb.occ_all().count_ones()).to_le_bytes());
            }
            std::fs::write(o, v).unwrap();
            continue;
        }
'''+a)
open('src/main.rs','w').write(s)
