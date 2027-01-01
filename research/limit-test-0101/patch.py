# Puts the hooks into src/ (kept as a script so that each edit must match exactly once). Already applied on this branch.
import re
def sub(f,pairs):
    s=open(f).read()
    for a,b in pairs:
        assert s.count(a)==1,(f,s.count(a),a[:90]); s=s.replace(a,b)
    open(f,'w').write(s)
L='#[cfg(feature = "limit")]\n'
sub('Cargo.toml',[('simd-pawns-only = []\n','simd-pawns-only = []\n# Research only (limit-test-0101): a free oracle inside the search.\nlimit = []\n')])
sub('src/main.rs',[
('    net_state: Option<Box<nnue::NnueState>>,\n}\n','    net_state: Option<Box<nnue::NnueState>>,\n    '+L+'    lim: Option<Box<search::limit::Lim>>,\n}\n'),
('            print!("{}", uci_options(cfg!(feature = "tune")));\n','            print!("{}", uci_options(cfg!(feature = "tune")));\n            '+L+'            print!("{}", search::limit::options());\n'),
('    fn clear_for_new_game(&mut self) {\n','    fn clear_for_new_game(&mut self) {\n        '+L+'        search::limit::new_game(self);\n'),
])
s=open('src/main.rs').read(); assert s.count('            net_state: None,\n')==2
open('src/main.rs','w').write(s.replace('            net_state: None,\n','            net_state: None,\n            '+L+'            lim: None,\n'))
sub('src/uci.rs',[('    if n == "ftstore" {\n','    '+L+'    if n.starts_with("lt") && crate::search::limit::set(&n, value.trim().parse().unwrap_or(0)) {\n        return;\n    }\n    if n == "ftstore" {\n')])
sub('src/search.rs',[
('const DARK_SQUARES: u64','#[cfg(feature = "limit")]\n#[path = "limit.rs"]\npub(crate) mod limit;\n\nconst DARK_SQUARES: u64'),
('    engine.prepare_for_search();\n\n    let start','    engine.prepare_for_search();\n    '+L+'    limit::start(engine);\n\n    let start'),
('    LAST_SEARCH_SCORE.with(|s| s.set(best_score));\n','    '+L+'    limit::finish(engine);\n    LAST_SEARCH_SCORE.with(|s| s.set(best_score));\n'),
# root
('    let mut best_move = None;\n    let mut best_score = -INF;\n    if search.root_nodes.is_empty() {','    '+L+'    limit::root_order(board, search, engine, root_moves, rep_stack, key, depth, alpha, beta);\n\n    let mut best_move = None;\n    let mut best_score = -INF;\n    if search.root_nodes.is_empty() {'),
('        let nodes_before = search.nodes;\n        let undo = board.make_move(mv);','        let nodes_before = search.nodes;\n        '+L+'        let word = if idx > 0 { limit::root_word(board, search, engine, mv, rep_stack, key, depth, alpha, idx) } else { limit::Word::default() };\n        let undo = board.make_move(mv);'),
('                ROOT_LMR_REDUCTION\n            } else {\n                0\n            };\n','                ROOT_LMR_REDUCTION\n            } else {\n                0\n            };\n            '+L+'            let reduction = limit::plies(reduction, &word, depth, limit::ROOT);\n'),
# node
('    // IIR: with no TT move the node is likely poorly ordered','    '+L+'    let lab = if excluded.is_none() && engine.lim.is_some() {\n        limit::node(board, search, engine, rep_stack, key, depth, alpha, beta, ply, prev_move, allow_null, in_check, cut_node)\n    } else {\n        None\n    };\n    '+L+'    let try_null = limit::try_null(&lab, engine);\n    #[cfg(not(feature = "limit"))]\n    let try_null = true;\n\n    // IIR: with no TT move the node is likely poorly ordered'),
('    if allow_null && excluded.is_none() && depth >= 3 && !in_check && beta - alpha <= 1 {\n        let side_c','    if allow_null && try_null && excluded.is_none() && depth >= 3 && !in_check && beta - alpha <= 1 {\n        let side_c'),
('    if !in_check\n        && excluded.is_none()\n        && beta - alpha <= 1\n        && depth >= crate::tunables::probcut_min_depth()','    if !in_check\n        && try_null\n        && excluded.is_none()\n        && beta - alpha <= 1\n        && depth >= crate::tunables::probcut_min_depth()'),
('    let threats = picker.threats;\n    let mut best = -INF;','    '+L+'    let mut drained = lab.as_ref().map(|x| limit::list(board, search, engine, x, &mut picker, rep_stack, key, alpha, ply, cut_node).into_iter());\n\n    let threats = picker.threats;\n    let mut best = -INF;'),
('        let Some((mv, stage)) = picker.next(board, engine) else {\n            break;\n        };\n        if Some(mv) == excluded {','        #[cfg(not(feature = "limit"))]\n        let picked = picker.next(board, engine);\n        '+L+'        let (mut truth, mut picked) = (None, None);\n        '+L+'        if let Some(it) = &mut drained {\n            if let Some(i) = it.next() {\n                truth = i.truth();\n                picked = Some((i.mv, i.stage));\n            }\n        } else {\n            picked = picker.next(board, engine);\n        }\n        let Some((mv, stage)) = picked else {\n            break;\n        };\n        if Some(mv) == excluded {'),
('                    search.excluded[ply] = Some(mv);\n                    // `depth` already','                    '+L+'                    let free = limit::singular(board, search, engine, rep_stack, key, (depth - crate::tunables::se_verify_depth_offset()) / 2 - in_check as i32, singular_beta, ply, mv, prev_move, in_check, cut_node);\n                    #[cfg(not(feature = "limit"))]\n                    let free: Option<i32> = None;\n                    search.excluded[ply] = Some(mv);\n                    // `depth` already'),
('                    let s = negamax(\n                        board,\n                        (depth - crate::tunables::se_verify_depth_offset()) / 2 - in_check as i32,\n                        singular_beta - 1,\n                        singular_beta,\n                        ply,\n                        search,\n                        engine,\n                        rep_stack,\n                        key,\n                        prev_move,\n                        false,\n                        Some(in_check),\n                        cut_node,\n                    );','                    let s = if let Some(s) = free { s } else { negamax(\n                        board,\n                        (depth - crate::tunables::se_verify_depth_offset()) / 2 - in_check as i32,\n                        singular_beta - 1,\n                        singular_beta,\n                        ply,\n                        search,\n                        engine,\n                        rep_stack,\n                        key,\n                        prev_move,\n                        false,\n                        Some(in_check),\n                        cut_node,\n                    ) };'),
('        // Not while every move searched so far is mated (as for the SEE\n','''        #[cfg(feature = "limit")]
        let word = match &lab {
            Some(x) => {
                let class = match stage {
                    Stage::Tt => 0,
                    Stage::GoodCapture => 1,
                    Stage::BadCapture => 2,
                    _ if prune_exempt => 3,
                    _ if coupled_history > 0 => 4,
                    _ => 5,
                };
                let kind = if pv_node { 2 } else { cut_node as usize };
                let b = limit::bucket(depth, idx, class, static_eval.map(|se| se - alpha), kind);
                let cap = if quiet { 0 } else { capture_history_score(engine, side, board, mv) };
                let (se, chk, men) = (static_eval.unwrap_or(0) - alpha, CheckInfo::new(board).gives_check(board, mv), board.bb.occ_all().count_ones());
                let note = || format!("{class} {kind} {se} {quiet_history} {quiet_continuation} {cap} {} {} {} {} {} {}", improving as u8, tt_pv as u8, in_check as u8, tt_entry.map_or(-1, |t| t.depth as i32), chk as u8, men);
                limit::word(board, search, engine, x, truth, mv, rep_stack, key, alpha, ply, cut_node, b, idx, &note)
            }
            None => limit::Word::default(),
        };
        #[cfg(feature = "limit")]
        if !in_check && beta - alpha <= 1 && idx > 0 && best > -(MATE_SCORE - 1000) && limit::skip(&word, depth, engine) {
            continue;
        }
        #[cfg(feature = "limit")]
        let rescued = limit::rescued(&word, engine);
        #[cfg(not(feature = "limit"))]
        let rescued = false;

        // Not while every move searched so far is mated (as for the SEE
'''),
('        if quiet\n            && !prune_exempt\n            && !in_check\n            && beta - alpha <= 1\n            && depth <= 3\n','        if quiet\n            && !rescued\n            && !prune_exempt\n            && !in_check\n            && beta - alpha <= 1\n            && depth <= 3\n'),
('        if quiet\n            && !prune_exempt\n            && !in_check\n            && beta - alpha <= 1\n            && depth <= crate::tunables::futility_max_depth()\n','        if quiet\n            && !rescued\n            && !prune_exempt\n            && !in_check\n            && beta - alpha <= 1\n            && depth <= crate::tunables::futility_max_depth()\n'),
('        if quiet\n            && !prune_exempt\n            && !in_check\n            && beta - alpha <= 1\n            && idx > 0\n            && depth <= crate::tunables::see_quiet_max_depth()','        if quiet\n            && !rescued\n            && !prune_exempt\n            && !in_check\n            && beta - alpha <= 1\n            && idx > 0\n            && depth <= crate::tunables::see_quiet_max_depth()'),
('        if stage == Stage::BadCapture\n            && !in_check\n            && !(depth == 1','        if stage == Stage::BadCapture\n            && !rescued\n            && !in_check\n            && !(depth == 1'),
('        let mut score;\n        if idx == 0 {\n            score = -negamax(\n                board,\n                depth - 1 + extension,','''        let mut score;
        #[cfg(feature = "limit")]
        let first_cut = {
            let r = limit::plies(0, &word, depth, limit::FIRST);
            if idx == 0 && r > 0 && !pv_node && !in_check {
                score = -negamax(board, depth - 1 - r, -beta, -alpha, ply + 1, search, engine, rep_stack, child_key, Some(mv), true, Some(gives_check), !cut_node);
                (score <= alpha || search.stop).then_some(score)
            } else {
                None
            }
        };
        #[cfg(not(feature = "limit"))]
        let first_cut: Option<i32> = None;
        if let Some(s) = first_cut {
            score = s;
        } else if idx == 0 {
            score = -negamax(
                board,
                depth - 1 + extension,'''),
('            let reduced = reduction > 0;\n            let reduced_depth = (depth - 1 - reduction).max(0);\n','''            #[cfg(feature = "limit")]
            let reduction = if in_check { reduction } else { limit::plies(reduction, &word, depth, limit::REDUCE) };
            #[cfg(feature = "limit")]
            let reduction = if limit::waste(key, mv) { (reduction - 2).max(0) } else { reduction };
            let reduced = reduction > 0;
            let reduced_depth = (depth - 1 - reduction).max(0);
'''),
('            if reduced && score > alpha && !search.stop {\n                score = -negamax(\n                    board,\n                    depth - 1,\n                    -alpha - 1,\n                    -alpha,\n                    ply + 1,','''            #[cfg(feature = "limit")]
            if reduced && score > alpha && !search.stop && limit::false_alarm(&word) {
                score = alpha;
            }
            if reduced && score > alpha && !search.stop {
                score = -negamax(
                    board,
                    depth - 1,
                    -alpha - 1,
                    -alpha,
                    ply + 1,'''),
# quiescence
('    while let Some((mv, stage)) = picker.next(board, engine) {\n        // In check we need every evasion','''    #[cfg(feature = "limit")]
    let mut drained = engine.lim.is_some().then(|| {
        limit::qlist(board, search, engine, &mut picker, rep_stack, key, alpha, beta - alpha > 1, ply, in_check, static_eval.map(|se| se - alpha)).into_iter()
    });
    loop {
        #[cfg(feature = "limit")]
        let picked = match &mut drained {
            Some(it) => it.next(),
            None => picker.next(board, engine),
        };
        #[cfg(not(feature = "limit"))]
        let picked = picker.next(board, engine);
        let Some((mv, stage)) = picked else { break };
        // In check we need every evasion'''),
])
