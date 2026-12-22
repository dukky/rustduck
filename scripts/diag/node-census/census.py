# Applied to ef6576f2 (repo root as cwd): node census by category; the added command "census" prints it

p='src/search.rs'; s=open(p).read()
def rep(a,b):
    global s
    c=s.count(a)
    assert c==1,(c,a[:90])
    s=s.replace(a,b)
rep("use std::sync::Arc;\n","""use std::sync::Arc;
/// Census (diagnosis only). W[k]: outermost inclusive nodes of category k. C: plain counters.
pub(crate) static mut W: [u64; 32] = [0; 32];
pub(crate) static mut C: [[u64; 24]; 24] = [[0; 24]; 24];
macro_rules! w { ($k:expr) => { unsafe { W[$k] } }; }
macro_rules! wset { ($k:expr, $v:expr) => {{ let v = $v; unsafe { W[$k] = v } }}; }
macro_rules! c { ($a:expr, $b:expr) => { unsafe { C[$a][$b] += 1 } }; ($a:expr, $b:expr, $n:expr) => {{ let n = $n; unsafe { C[$a][$b] += n } }}; }
""")
# null move
rep("            let reduction = params.null_reduction_base + depth / params.null_reduction_depth_div;\n","            let reduction = params.null_reduction_base + depth / params.null_reduction_depth_div;\n            let (cn0, cw0, cw1) = (search.nodes, w!(0), w!(1));\n")
rep("            if score >= beta {\n                // A mate found","            if score < beta { wset!(0, cw0 + search.nodes - cn0); }\n            wset!(1, cw1 + search.nodes - cn0);\n            if score >= beta {\n                // A mate found")
# probcut (failed attempts only)
rep("            let see_threshold = probcut_beta - se;\n","            let see_threshold = probcut_beta - se;\n            let (cn0, cw2) = (search.nodes, w!(2));\n")
rep("                    return score;\n                }\n            }\n        }\n    }\n\n    let counter_move","                    return score;\n                }\n            }\n            wset!(2, cw2 + search.nodes - cn0);\n        }\n    }\n\n    let counter_move")
# loop start
rep("    futile_node &= node_futility <= alpha;\n\n    loop {","    futile_node &= node_futility <= alpha;\n    let (ln0, lw) = (search.nodes, unsafe { W });\n    let node_null = beta - alpha <= 1;\n    loop {")
# singular
rep("                    search.excluded[ply] = Some(mv);\n","                    search.excluded[ply] = Some(mv);\n                    let (cn0, cw3) = (search.nodes, w!(3));\n")
rep("                    search.excluded[ply] = None;\n","                    search.excluded[ply] = None;\n                    wset!(3, cw3 + search.nodes - cn0);\n                    c!(0, if s < singular_beta {0} else if singular_beta >= beta && beta - alpha <= 1 {1} else if tt_score >= beta {2} else {3}, search.nodes - cn0);\n")
# per-move
rep("        let gives_check = board.is_in_check(board.side_to_move);\n\n        let mut score;","        let gives_check = board.is_in_check(board.side_to_move);\n        let (mn0, mw) = (search.nodes, unsafe { W });\n        let mut score;")
rep("            if reduced && score > alpha && !search.stop {\n","            let (rn0, rw) = (search.nodes, unsafe { W });\n            if reduced { c!(1, 0); if score > alpha { c!(1, 1); } }\n            if reduced && score > alpha && !search.stop {\n")
rep("""                    !cut_node,
                );
            }

            if score > alpha && score < beta && !search.stop {""","""                    !cut_node,
                );
                if score <= alpha { c!(1, 2); wset!(4, rw[4] + search.nodes - rn0); }
            }

            if score > alpha && score < beta && !search.stop {""")
rep("        if alpha >= beta {\n            let bonus = history_bonus(depth);","""        if alpha >= beta {
            c!(2, idx.min(23)); c!(3, (depth.max(0) as usize).min(23));
            if tt_move.is_some() { c!(4, idx.min(23)); }
            if node_null && idx > 0 {
                let mark = |k: usize| { let inner = w!(k) - mw[k]; wset!(k, lw[k] + (mn0 - ln0) + inner); };
                mark(5);
                if tt_move.is_some() { mark(6); } else { mark(7); }
                if quiet { mark(8); } else { mark(9); }
                if depth <= 3 { mark(10); } else if depth <= 6 { mark(11); } else { mark(12); }
                if in_check { mark(13); }
            }
            let bonus = history_bonus(depth);""")
rep("    if excluded.is_some() {\n        // Only the excluded","""    if node_null && excluded.is_none() {
        let db = (depth.max(0) as usize).min(23);
        c!(5, db);
        c!(6, db, idx as u64);
        wset!(14, lw[14] + search.nodes - ln0);
        if in_check { wset!(15, lw[15] + search.nodes - ln0); }
        if tt_pv { wset!(17, lw[17] + search.nodes - ln0); }
    }
    if excluded.is_some() {
        // Only the excluded""")
# qsearch
rep("    let in_check = handoff.map_or_else(","    let fromneg = handoff.is_some();\n    c!(7, if fromneg {0} else {1});\n    let in_check = handoff.map_or_else(")
rep("    if let Some(stand_pat) = static_eval {\n        if stand_pat >= beta {\n","""    if in_check { c!(7, 2); }
    if let Some(stand_pat) = static_eval {
        c!(8, if fromneg {0} else {1});
        if stand_pat >= beta {
            c!(8, if fromneg {2} else {3});
""")
a="""        let undo = board.make_move(mv);
        let child_key = prefetched_child_key(early, key, board, mv, undo, engine);
        if let Some(st) = board.nnue.as_deref() {
            st.prefetch_pending();
        }
        rep_stack.push(child_key);
"""
rep(a+"        let score = -quiescence(","        let cap_v = board.squares[mv.to() as usize].map_or(if mv.is_en_passant() {100} else {0}, |p| piece_value(p.kind)) + mv.promotion().map_or(0, piece_value);\n"+a+"        let qn0 = search.nodes;\n        let q_alpha = alpha;\n        let score = -quiescence(")
rep("""        if search.stop {
            return 0;
        }

        if score >= beta {
            engine""","""        if search.stop {
            return 0;
        }
        if let Some(se) = static_eval {
            // what is still missing after winning the piece outright, 50 cp buckets; 12 = [0, 50)
            let gap = ((q_alpha - se - cap_v).div_euclid(50) + 12).clamp(0, 23) as usize;
            c!(9, gap); c!(10, gap, search.nodes - qn0); if score > q_alpha { c!(11, gap); }
        } else { c!(12, 0); c!(12, 1, search.nodes - qn0); }

        if score >= beta {
            engine""")
# root
rep("        search.root_nodes[root_node_index(mv)] += search.nodes - nodes_before;\n","""        search.root_nodes[root_node_index(mv)] += search.nodes - nodes_before;
        {
            let dn = search.nodes - nodes_before;
            if search.stop { c!(13, 3, dn); }
            else if idx == 0 { c!(13, 0, dn); } else if score > alpha { c!(13, 1, dn); } else { c!(13, 2, dn); c!(14, idx.min(23), dn); c!(15, idx.min(23)); }
        }
""")
rep("        if result.0 <= alpha {\n            alpha = (alpha","        if result.0 <= alpha {\n            c!(16, 0);\n            alpha = (alpha")
rep("        if result.0 >= beta {\n            beta = (beta + widen)","        if result.0 >= beta {\n            c!(16, 1);\n            beta = (beta + widen)")
open(p,'w').write(s)
p='src/evalcache.rs'; s=open(p).read()
rep("        if let Some(eval) = slot.get(key) {\n            return eval;","        unsafe { crate::search::C[17][0] += 1; }\n        if let Some(eval) = slot.get(key) {\n            unsafe { crate::search::C[17][1] += 1; }\n            return eval;")
open(p,'w').write(s)
p='src/main.rs'; s=open(p).read()
rep('        if cmd.starts_with("bench") {','        if cmd == "census" {\n            unsafe {\n                println!("W {:?}", *std::ptr::addr_of!(search::W));\n                for (i, r) in (*std::ptr::addr_of!(search::C)).iter().enumerate() { println!("C{i} {r:?}"); }\n            }\n            continue;\n        }\n        if cmd.starts_with("bench") {')
open(p,'w').write(s)
