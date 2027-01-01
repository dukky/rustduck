# The hooks of src/survive.rs (already applied on this branch); each edit must match exactly once.
def sub(f,pairs):
    s=open(f).read()
    for a,b in pairs:
        assert s.count(a)==1,(f,s.count(a),a[:90]); s=s.replace(a,b)
    open(f,'w').write(s)
sub('src/main.rs',[('            print!("{}", uci_options(cfg!(feature = "tune")));\n','            print!("{}", uci_options(cfg!(feature = "tune")));\n            print!("{}", search::survive::options());\n')])
sub('src/uci.rs',[('    if n == "ftstore" {\n','    if n.starts_with("surv") && crate::search::survive::set(&n, value.trim().parse().unwrap_or(0)) {\n        return;\n    }\n    if n == "ftstore" {\n')])
sub('src/search.rs',[
('const DARK_SQUARES: u64','#[path = "survive.rs"]\npub(crate) mod survive;\n\nconst DARK_SQUARES: u64'),
('    LAST_SEARCH_SCORE.with(|s| s.set(best_score));\n','    survive::report();\n    LAST_SEARCH_SCORE.with(|s| s.set(best_score));\n'),
('    futile_node &= node_futility <= alpha;\n','''    futile_node &= node_futility <= alpha;
    // Research: quiets this node may still keep although a rule prunes them, and whether its survivor has had its ply.
    let mut keep_left = if !in_check && beta - alpha <= 1 && excluded.is_none() && depth >= survive::get(&survive::KEEP_DEPTH) {
        survive::get(&survive::KEEP)
    } else {
        0
    };
    let mut ply_given = false;
'''),
('        if futile_node && idx > 0 && picker.quiets_next() {','        if futile_node && idx > 0 && keep_left == 0 && picker.quiets_next() {'),
('''            if idx >= limit.max(1) {
''','''            if idx >= limit.max(1) {
                if keep_left > 0 {
                    if !survive::keep(board, search, engine, rep_stack, key, mv, alpha, ply) {
                        if search.stop {
                            return 0;
                        }
                        continue;
                    }
                    keep_left -= 1;
                    kept = survive::get(&survive::SIGN) != 2;
                    if !kept {
                        continue;
                    }
                } else {
'''),
('''                if crate::tunables::lmp_hist_mul_16() == 0 {
                    picker.bufs.quiets.clear();
                }
                continue;
            }
''','''                if crate::tunables::lmp_hist_mul_16() == 0 {
                    picker.bufs.quiets.clear();
                }
                continue;
                }
            }
'''),
('        // Not while every move searched so far is mated (as for the SEE\n','        let mut kept = false;\n        // Not while every move searched so far is mated (as for the SEE\n'),
('''            && depth <= crate::tunables::futility_max_depth()
            && idx > 0
        {''','''            && depth <= crate::tunables::futility_max_depth()
            && idx > 0
            && !kept
        {'''),
('''                if !ci.gives_check(board, mv) {
                    best = best.max(futility_value);
''','''                if !ci.gives_check(board, mv) {
                    if keep_left > 0 && survive::keep(board, search, engine, rep_stack, key, mv, alpha, ply) {
                        keep_left -= 1;
                        kept = survive::get(&survive::SIGN) != 2;
                    }
                    if search.stop {
                        return 0;
                    }
                }
                if !kept && !ci.gives_check(board, mv) {
                    best = best.max(futility_value);
'''),
('                    if futile_node {\n                        futile_node = false;','                    if futile_node && keep_left == 0 {\n                        futile_node = false;'),
('            && idx > 0\n            && depth <= crate::tunables::see_quiet_max_depth()','            && idx > 0\n            && !kept\n            && depth <= crate::tunables::see_quiet_max_depth()'),
('''                whole_plies(late.reduction(engine.lmr_table[d][m] + crate::tunables::lmr_full_1024() * full / FULL_SPAN, depth, &engine.search_params), depth)
''','''                let mut r = late.reduction(engine.lmr_table[d][m] + crate::tunables::lmr_full_1024() * full / FULL_SPAN, depth, &engine.search_params);
                let (back, refuted) = (survive::get(&survive::BACK), survive::get(&survive::REFUTED));
                if back + refuted != 0
                    && !pv_node
                    && !gives_check
                    && excluded.is_none()
                    && depth >= survive::get(&survive::BACK_DEPTH)
                    && (back != 0 && !ply_given && whole_plies(r, depth) >= 1 || refuted != 0 && late.near_alpha)
                {
                    let word = survive::ask(board, search, engine, rep_stack, child_key, mv, alpha, ply, 0);
                    if word == survive::Word::Survives && back != 0 && !ply_given {
                        ply_given = true;
                        survive::count(0);
                        if survive::get(&survive::SIGN) != 2 {
                            r -= back;
                        }
                    } else if word == survive::Word::Refuted && refuted != 0 && late.near_alpha {
                        survive::count(2);
                        if survive::get(&survive::SIGN) != 2 {
                            r += refuted;
                        }
                    }
                }
                whole_plies(r, depth)
'''),
])
