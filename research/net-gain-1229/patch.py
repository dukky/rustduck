import re
def sub(f,prs):
    s=open(f).read()
    for a,b,*n in prs:
        n=n[0] if n else 1
        assert s.count(a)==n,(f,a[:80],s.count(a))
        s=s.replace(a,b)
    open(f,'w').write(s)
sub('src/main.rs',[
('mod nnue;\n','mod nnue;\n#[path = "old/nnue.rs"]\n#[allow(dead_code)]\nmod onnue;\nmod twonets;\n'),
('    nnue: Option<Box<nnue::NnueState>>,\n}','    nnue: Option<Box<nnue::NnueState>>,\n    /// The net before, with accumulators of its own.\n    onnue: Option<Box<onnue::NnueState>>,\n}'),
('            nnue: None,\n','            nnue: None,\n            onnue: None,\n'),
('            st.refresh(self);\n            self.nnue = Some(st);\n        }\n','            st.refresh(self);\n            self.nnue = Some(st);\n        }\n        if let Some(mut st) = self.onnue.take() {\n            st.refresh(self);\n            self.onnue = Some(st);\n        }\n'),
('    /// A copy of the board for a helper thread.','''    /// Attach the nets some use reads, and only those.
    fn attach_both(&mut self, new: std::sync::Arc<nnue::Network>, old: std::sync::Arc<onnue::Network>) {
        let [use_old, use_new] = twonets::active();
        self.attach_nnue(use_new.then_some(new));
        self.hce_live = false;
        let had = self.onnue.take();
        self.onnue = use_old.then(|| match had {
            Some(mut st) if st.uses(&old) => {
                st.refresh(self);
                st
            }
            _ => Box::new(onnue::NnueState::new(old, self)),
        });
    }

    /// A copy of the board for a helper thread.'''),
('            st.push_move(self, mv);\n            self.nnue = Some(st);\n        }\n','            st.push_move(self, mv);\n            self.nnue = Some(st);\n        }\n        if let Some(mut st) = self.onnue.take() {\n            st.push_move(self, mv);\n            self.onnue = Some(st);\n        }\n'),
('        if let Some(st) = self.nnue.as_mut() {\n            st.pop();\n        }\n','        if let Some(st) = self.nnue.as_mut() {\n            st.pop();\n        }\n        if let Some(st) = self.onnue.as_mut() {\n            st.pop();\n        }\n'),
('    corr: hugebox::HugeBox<search::CorrectionHistory>,','    /// One per net: each learns the error of its own net only.\n    corr: [hugebox::HugeBox<search::CorrectionHistory>; 2],\n    old_net: std::sync::Arc<onnue::Network>,'),
('            corr: search::CorrectionHistory::new_boxed(),','            corr: [search::CorrectionHistory::new_boxed(), search::CorrectionHistory::new_boxed()],\n            old_net: std::sync::Arc::new(onnue::Network::embedded()),'),
('        self.corr.clear();','        self.corr.iter_mut().for_each(|c| c.clear());'),
('            corr: self.corr.clone(),','            corr: self.corr.clone(),\n            old_net: self.old_net.clone(),'),
('/// The embedded net as plain little-endian','pub(crate) const OLD_NET_FILE: &[u8] = include_bytes!("../net/old.bin");\n\n/// The embedded net as plain little-endian'),
])
sub('src/evalcache.rs',[
('    entries: crate::hugemem::HashTable<Entry>,\n','    entries: [crate::hugemem::HashTable<Entry>; 2],\n    /// (new - old, position) of the positions seen last, for the control `Stranger`.\n    strangers: Vec<(u64, i32)>,\n'),
('Self { entries: unsafe { crate::hugemem::HashTable::zeroed(EVAL_CACHE_SIZE) }, ','Self { entries: [0; 2].map(|_| unsafe { crate::hugemem::HashTable::zeroed(EVAL_CACHE_SIZE) }), strangers: vec![(0, 0); 1024], '),
('        self.entries.all_mut().fill(Entry::EMPTY);\n','        self.entries.iter_mut().for_each(|e| e.all_mut().fill(Entry::EMPTY));\n        self.strangers.fill((0, 0));\n'),
('self.entries.at(key) as *const Entry','self.entries[1].at(key) as *const Entry'),
('''    pub(crate) fn eval(&mut self, board: &Board, key: u64) -> i32 {
        match self.entries.at(key).get(key) {
            Some(eval) => eval,
            None => self.miss(board, key),''','''    pub(crate) fn eval(&mut self, board: &Board, key: u64, net: usize) -> i32 {
        match self.entries[net].at(key).get(key) {
            Some(eval) => eval,
            None => self.miss(board, key, net),'''),
('fn miss(&mut self, board: &Board, key: u64) -> i32 {','fn miss(&mut self, board: &Board, key: u64, net: usize) -> i32 {'),
('''        let eval = match &board.nnue {
            Some(st) => nnue_for_side(board, st),
            None => eval_for_side_cached(board, &mut self.pawns),
        };''','''        let mut eval = if net == 0 {
            old_for_side(board)
        } else {
            match &board.nnue {
                Some(st) => nnue_for_side(board, st),
                None => eval_for_side_cached(board, &mut self.pawns),
            }
        };
        if net == 1 && crate::twonets::STRANGER.load(std::sync::atomic::Ordering::Relaxed) != 0 {
            let old = self.eval(board, key, 0);
            let slot = &mut self.strangers[(key >> 40) as usize & 1023];
            let other = std::mem::replace(slot, (key, eval - old)).1;
            eval = old + other;
        }'''),
('*self.entries.at_mut(key)','*self.entries[net].at_mut(key)'),
('impl EvalCache {','''/// The old net's eval for the side to move, in engine units.
#[inline(always)]
fn old_for_side(board: &Board) -> i32 {
    let st = board.onnue.as_deref().expect("the old net is attached");
    st.evaluate(board.side_to_move, board.bb.occ_all().count_ones()) / crate::eval::NNUE_EVAL_DIV
}

impl EvalCache {'''),
])
sub('src/uci.rs',[
('    if n == "hash" {','    if twonets::set_option(&n, value) {\n        engine.clear_for_new_game();\n        return;\n    }\n    if n == "hash" {'),
])
sub('src/tt.rs',[('        let mut seed = 0x9e3779b97f4a7c15u64;\n        let mut piece','        // Control: the same engine under another hash seed.\n        let mut seed = 0x9e3779b97f4a7c15u64;\n        if let Ok(s) = crate::env_var("ZSEED") {\n            seed ^= splitmix64(&mut s.parse::<u64>().expect("RUSTDUCK_ZSEED"));\n        }\n        let mut piece')])
sub('src/search.rs',[
('''    corr_eval: i32,
    bound: Bound,
) {''','''    corr_evals: [i32; 2],
    bound: Bound,
) {'''),
('''    match bound {
        Bound::Lower if best <= corr_eval => return,
        Bound::Upper if best >= corr_eval => return,
        _ => {}
    }
    engine.corr.update(idx, depth, best - corr_eval);
''','''    // Each table by its own net's corrected value: whether the result says
    // anything about it, and by how much, is a question of that net.
    let active = twonets::active();
    for n in 0..2 {
        let corr_eval = corr_evals[n];
        match bound {
            _ if !active[n] => continue,
            Bound::Lower if best <= corr_eval => continue,
            Bound::Upper if best >= corr_eval => continue,
            _ => {}
        }
        engine.corr[n].update(idx, depth, best - corr_eval);
    }
'''),
('''/// Folds a finished negamax node into''','''/// Values of a position not in check by the old and the new net (0 for a net
/// nothing reads): as the net gives them, and with their correction. The hash
/// table's value field is not read: it could only say what one net said, and
/// the evaluation is a pure function of the position (kept by `eval_cache`,
/// one table for each net), so reading it or not cannot change a search.
#[inline(always)]
fn both_values(engine: &mut EngineState, board: &Board, key: u64, idx: &CorrIdx) -> ([i32; 2], [i32; 2]) {
    let active = twonets::active();
    let (mut raw, mut ce) = ([0; 2], [0; 2]);
    for n in 0..2 {
        if active[n] {
            raw[n] = engine.eval_cache.eval(board, key, n);
            let scaled = scale_static_eval(board, raw[n], &engine.search_params);
            ce[n] = match twonets::corr_mode() {
                0 => engine.corr[n].apply(idx, scaled),
                1 => scaled.clamp(-CORR_EVAL_BOUND, CORR_EVAL_BOUND),
                _ => engine.corr[1 - n].apply(idx, scaled),
            };
        }
    }
    (raw, ce)
}

/// Folds a finished negamax node into'''),
('''        let raw = root_entry
            .and_then(|e| e.static_eval())
            .unwrap_or_else(|| engine.eval_cache.eval(board, key));
        let corr = engine.corr.apply(&CorrIdx::new(board, None), scale_static_eval(board, raw, &engine.search_params));
''','''        let corr = both_values(engine, board, key, &CorrIdx::new(board, None)).1[twonets::net(twonets::RED)];
'''),
('''        return eval_for_side(board);
    }''','''        return engine.eval_cache.eval(board, key, twonets::net(twonets::QS));
    }'''),
('''    let raw_static_eval = corr_idx.map(|ci| {
        engine.corr.prefetch(&ci);
        tt_entry
            .and_then(|entry| entry.static_eval())
            .unwrap_or_else(|| engine.eval_cache.eval(board, key))
    });
    let corr_eval = raw_static_eval
        .zip(corr_idx)
        .map(|(raw, ci)| engine.corr.apply(&ci, scale_static_eval(board, raw, &engine.search_params)));
    let static_eval = corr_eval.map(|ce| tt_refine_eval(tt_entry, ce, ply, board.halfmove_clock));
    search.static_evals[ply] = static_eval.unwrap_or(NO_EVAL);
''','''    let values = corr_idx.map(|ci| both_values(engine, board, key, &ci));
    let raw_static_eval = values.map(|(raw, _)| raw[twonets::net(twonets::QS)]);
    let corr_eval = values.map(|(_, ce)| ce);
    let refined = corr_eval.map(|ce| ce.map(|v| tt_refine_eval(tt_entry, v, ply, board.halfmove_clock)));
    if twonets::dumping() {
        if let (Some((raw, ce)), Some(se), None) = (values, refined, excluded) {
            twonets::dump(if pv_node { 'P' } else { 'N' }, key, depth, ply, alpha, beta, raw, ce, se, board);
        }
    }
    // The value as each use sees it.
    let value_for = |u: usize| refined.map(|se| se[twonets::net(u)]);
    let static_eval = value_for(twonets::RED);
    search.static_evals[ply] = static_eval.unwrap_or(NO_EVAL);
'''),
('''    if let Some(se) = static_eval {
        if excluded.is_none() && beta''','''    if let Some(se) = value_for(twonets::RFP) {
        if excluded.is_none() && beta'''),
('has_non_pawn && static_eval.is_some_and(','has_non_pawn && value_for(twonets::NULL).is_some_and('),
('if let (false, Some(se)) = (tt_says_no, static_eval)','if let (false, Some(se)) = (tt_says_no, value_for(twonets::PROB))'),
('let node_futility = static_eval.map_or(','let node_futility = value_for(twonets::FUT).map_or('),
('let futility_value = static_eval.map_or(','let futility_value = value_for(twonets::FUT).map_or('),
('-engine.eval_cache.eval(board, child_key) >','-engine.eval_cache.eval(board, child_key, twonets::net(twonets::RED)) >'),
('''    let raw_static_eval = corr_idx.map(|ci| {
        engine.corr.prefetch(&ci);
        tt_entry
            .and_then(|entry| entry.static_eval())
            .unwrap_or_else(|| engine.eval_cache.eval(board, key))
    });
''','''    let values = corr_idx.map(|ci| both_values(engine, board, key, &ci));
    let raw_static_eval = values.map(|(raw, _)| raw[twonets::net(twonets::QS)]);
'''),
('''    let static_eval = raw_static_eval
        .zip(corr_idx)
        .map(|(raw, ci)| (scale_static_eval(board, raw, &engine.search_params), ci))
        .map(|(raw, ci)| tt_refine_eval(tt_entry, engine.corr.apply(&ci, raw), ply, board.halfmove_clock));
''','''    let refined = values.map(|(_, ce)| ce.map(|v| tt_refine_eval(tt_entry, v, ply, board.halfmove_clock)));
    if twonets::dumping() {
        if let (Some((raw, ce)), Some(se)) = (values, refined) {
            twonets::dump('Q', key, 0, ply, alpha, beta, raw, ce, se, board);
        }
    }
    let static_eval = refined.map(|se| se[twonets::net(twonets::QS)]);
'''),
('    // Refresh the NNUE accumulators for this search or detach them for HCE.\n    board.attach_nnue(engine.active_net());','    // Refresh the accumulators of the nets this search reads.\n    board.attach_both(engine.nnue_net.clone().expect("a net"), engine.old_net.clone());'),
])
s=open('src/search.rs').read()
s=s.replace('        if let Some(st) = board.nnue.as_deref() {\n            st.prefetch_pending();\n        }\n','')
s=s.replace('engine.corr.apply(&idx, 0)','engine.corr[1].apply(&idx, 0)')
open('src/search.rs','w').write(s)
