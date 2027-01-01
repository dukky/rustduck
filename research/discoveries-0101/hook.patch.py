p='src/search.rs'; s=open(p).read()
def sec(a,b): 
    i=s.index(a); return i, s.index(b,i+10)
def rep(x,a,b,n=1):
    c=x.count(a); assert c==n,(c,a); return x.replace(a,b)
# ---- root
i,j=sec("fn search_root(","pub(crate) fn print_info"); x=s[i:j]
x=rep(x,"""        let bonus = crate::disc::push(mv);
        let (alpha_real, beta_real) = (alpha, beta);
        let (alpha, beta) = if bonus == 0 { (alpha, beta) } else { ((alpha - bonus).max(-INF), (beta - bonus).min(INF)) };
        let mut score;
""","""        let bonus = crate::disc::push(mv);
        let score = {
        let (alpha, beta) = if bonus == 0 { (alpha, beta) } else { ((alpha - bonus).max(-INF), (beta - bonus).min(INF)) };
        let mut score;
""")
x=rep(x,"""        let (score, beta) = (score + bonus, beta_real);
        let _ = alpha_real;
        crate::disc::root(mv, score);
""","""        score + bonus
        };
        crate::disc::root(mv, score);
""")
s=s[:i]+x+s[j:]
# ---- negamax
i,j=sec("fn negamax(","/// negamax after the draw"); x=s[i:j]
x=rep(x,"        return eval_for_side(board);","        crate::disc::set(crate::disc::other());\n        return eval_for_side(board);")
x=rep(x,"    if board.halfmove_clock >= 100 {","    crate::disc::set(crate::disc::draw());\n    if board.halfmove_clock >= 100 {")
x=rep(x,"""    negamax_body(
        board,""","""    let v = negamax_body(
        board,""")
x=rep(x,"""    )
    .max(floor)
}""","""    );
    if v < floor {
        crate::disc::set(crate::disc::draw());
    }
    v.max(floor)
}""")
s=s[:i]+x+s[j:]
# ---- body
i,j=sec("fn negamax_body(","/// |quiescence - static eval|"); x=s[i:j]
x=rep(x,"        cold_path();\n        return alpha;","        cold_path();\n        crate::disc::set(crate::disc::other());\n        return alpha;")
x=rep(x,"            let tt_score = score_from_tt(entry.score, ply);\n            match entry.bound {","            let tt_score = score_from_tt(entry.score, ply);\n            crate::disc::set(crate::disc::from_tt(key, entry));\n            match entry.bound {")
x=rep(x,"    search.static_evals[ply] = static_eval.unwrap_or(NO_EVAL);","    search.static_evals[ply] = static_eval.unwrap_or(NO_EVAL);\n    if raw_static_eval.is_some() && excluded.is_none() {\n        crate::disc::visit(board, key, ply);\n    }")
x=rep(x,"            if se - margin >= beta {\n","            if se - margin >= beta {\n                crate::disc::set(crate::disc::source(key, corr_eval, static_eval, tt_entry));\n")
x=rep(x,"            if score >= beta {\n                // A mate found","            if score >= beta {\n                crate::disc::set(crate::disc::child(None));\n                // A mate found")
x=rep(x,"                if score >= probcut_beta {\n                    engine.tt.store(","                if score >= probcut_beta {\n                    crate::disc::set(crate::disc::child(Some(mv)));\n                    crate::disc::stored(key, score_to_tt(score, ply), Bound::Lower, crate::disc::get());\n                    engine.tt.store(")
x=rep(x,"    if search.move_buf.is_empty() {\n        cold_path();","    if search.move_buf.is_empty() {\n        cold_path();\n        crate::disc::set(crate::disc::other());")
x=rep(x,"    let mut best_move = None;\n","    let mut best_move = None;\n    let mut best_src = crate::disc::other();\n")
x=rep(x,"                    best = best.max(node_futility);","                    if node_futility > best {\n                        best_src = crate::disc::futile(key);\n                    }\n                    best = best.max(node_futility);")
x=rep(x,"                    best = best.max(futility_value);","                    if futility_value > best {\n                        best_src = crate::disc::futile(key);\n                    }\n                    best = best.max(futility_value);")
x=rep(x,"                        return singular_beta\n","                        crate::disc::set(crate::disc::other());\n                        return singular_beta\n")
x=rep(x,"            best = score;\n            best_move = Some(mv);","            best = score;\n            best_src = crate::disc::child(Some(mv));\n            best_move = Some(mv);")
x=rep(x,"                engine.tt.store(\n                    key,\n                    depth,\n                    score_to_tt(alpha, ply),","                crate::disc::stored(key, score_to_tt(alpha, ply), Bound::Lower, best_src);\n                engine.tt.store(\n                    key,\n                    depth,\n                    score_to_tt(alpha, ply),")
x=rep(x,"            return alpha;\n        }\n        if quiet {","            crate::disc::set(best_src);\n            return alpha;\n        }\n        if quiet {")
x=rep(x,"    if excluded.is_some() {\n        // Only","    crate::disc::set(best_src);\n    if excluded.is_some() {\n        // Only")
x=rep(x,"    engine\n        .tt\n        .store(key, depth, score_to_tt(best, ply)","    crate::disc::stored(key, score_to_tt(best, ply), bound, best_src);\n    engine\n        .tt\n        .store(key, depth, score_to_tt(best, ply)")
s=s[:i]+x+s[j:]
# ---- quiescence
i,j=sec("fn quiescence(\n","fn order_moves("); x=s[i:j]
x=rep(x,"    let mut floor = -INF;\n","    let mut floor = -INF;\n    crate::disc::set(crate::disc::draw());\n")
x=rep(x,"            let tt_score = score_from_tt(entry.score, ply);\n","            let tt_score = score_from_tt(entry.score, ply);\n            crate::disc::set(if tt_score < floor { crate::disc::draw() } else { crate::disc::from_tt(key, entry) });\n")
x=rep(x,"""    let static_eval = raw_static_eval
        .zip(corr_idx)
        .map(|(raw, ci)| (scale_static_eval(board, raw, &engine.search_params), ci))
        .map(|(raw, ci)| tt_refine_eval(tt_entry, engine.corr.apply(&ci, raw), ply, board.halfmove_clock));
""","""    let corr_eval = raw_static_eval
        .zip(corr_idx)
        .map(|(raw, ci)| (scale_static_eval(board, raw, &engine.search_params), ci))
        .map(|(raw, ci)| engine.corr.apply(&ci, raw));
    let static_eval = corr_eval.map(|ce| tt_refine_eval(tt_entry, ce, ply, board.halfmove_clock));
    let mut best_src = if floor == 0 { crate::disc::draw() } else { crate::disc::other() };
    if raw_static_eval.is_some() {
        crate::disc::visit(board, key, ply);
    }
""")
x=rep(x,"            if stalemated(board, &mut search.move_buf) {\n                return 0;\n            }\n            return stand_pat;","            if stalemated(board, &mut search.move_buf) {\n                crate::disc::set(crate::disc::draw());\n                return 0;\n            }\n            crate::disc::set(crate::disc::source(key, corr_eval, static_eval, tt_entry));\n            return stand_pat;")
x=rep(x,"        best = best.max(stand_pat);","        if stand_pat > best {\n            best_src = crate::disc::source(key, corr_eval, static_eval, tt_entry);\n        }\n        best = best.max(stand_pat);")
x=rep(x,"    if search.move_buf.is_empty() {\n        if in_check {","    if search.move_buf.is_empty() {\n        crate::disc::set(crate::disc::draw());\n        if in_check {")
x=rep(x,"            return 0;\n        }\n        return best;","            return 0;\n        }\n        crate::disc::set(best_src);\n        return best;")
x=rep(x,"        if score >= beta {\n            engine","        if score >= beta {\n            crate::disc::set(crate::disc::child(Some(mv)));\n            crate::disc::stored(key, score_to_tt(score, ply), Bound::Lower, crate::disc::get());\n            engine")
x=rep(x,"        best = best.max(score);","        if score > best {\n            best_src = crate::disc::child(Some(mv));\n        }\n        best = best.max(score);")
x=rep(x,"    engine\n        .tt\n        .store(key, 0, score_to_tt(best, ply)","    crate::disc::set(best_src);\n    crate::disc::stored(key, score_to_tt(best, ply), bound, best_src);\n    engine\n        .tt\n        .store(key, 0, score_to_tt(best, ply)")
s=s[:i]+x+s[j:]
open(p,'w').write(s)
p='src/evalcache.rs'; x=open(p).read()
x=rep(x,"        if let Ok(e) = i16::try_from(eval) {","        let eval = eval + crate::disc::shift(board, key);\n        if let Ok(e) = i16::try_from(eval) {"); open(p,'w').write(x)
p='src/main.rs'; x=open(p).read()
x=rep(x,"mod datagen;\n","mod datagen;\nmod disc;\n")
x=rep(x,"        if cmd.starts_with(\"tune \") {","        #[cfg(feature = \"disc\")]\n        if cmd.starts_with(\"disc \") {\n            disc::command(cmd);\n            continue;\n        }\n        if cmd.starts_with(\"tune \") {"); open(p,'w').write(x)
p='src/nnue_head.rs'; x=open(p).read()
x=rep(x,"        #[cfg(target_arch = \"x86_64\")]\n        return kernels::l1_rest(self, b, x, nnz, n);","        #[cfg(feature = \"disc\")]\n        return self.rest(b, &kernels::l1(self, b, x, &nnz[..n]));\n        #[cfg(all(target_arch = \"x86_64\", not(feature = \"disc\")))]\n        return kernels::l1_rest(self, b, x, nnz, n);")
x=rep(x,"        #[cfg(not(target_arch = \"x86_64\"))]\n        {\n            let z1","        #[cfg(all(not(target_arch = \"x86_64\"), not(feature = \"disc\")))]\n        {\n            let z1")
x=rep(x,"        let mut t = [0.0f32; H2];\n        for m in 0..H2 {\n            let c = z2[m].clamp(0.0, 1.0);\n            t[m] = self.w3[b][m] * (c * c);","        #[cfg(feature = \"disc\")]\n        crate::disc::hidden(b, &z2, z[H1 - 1]);\n        let mut t = [0.0f32; H2];\n        for m in 0..H2 {\n            let c = z2[m].clamp(0.0, 1.0);\n            t[m] = self.w3[b][m] * (c * c);")
open(p,'w').write(x)
