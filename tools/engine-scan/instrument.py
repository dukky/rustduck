"""Copies the engine source tree to DEST and adds the scan counters. usage: instrument.py SRC DEST"""
import sys, shutil, os
src, dst = sys.argv[1:3]
os.makedirs(dst, exist_ok=True)
for x in ('Cargo.toml', 'Cargo.lock'): shutil.copy(f'{src}/{x}', dst)
for x in ('src', 'net'):
    shutil.rmtree(f'{dst}/{x}', ignore_errors=True); shutil.copytree(f'{src}/{x}', f'{dst}/{x}')
shutil.copy(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'scan.rs'), f'{dst}/src/scan.rs')
def sub(f, *prs):
    p = f'{dst}/src/{f}'; t = open(p).read()
    for a, b, n in prs:
        assert t.count(a) == n, (f, a, t.count(a)); t = t.replace(a, b)
    open(p, 'w').write(t)
sub('main.rs', ('mod search;\n', 'mod scan;\n#[global_allocator]\nstatic GA: scan::Counting = scan::Counting;\nmod search;\n', 1),
    ('        if cmd == "perfttest" {', '        if cmd == "scan" { scan::dump(); flush_stdout(); continue; }\n        if cmd == "perfttest" {', 1))
sub('nnue.rs', ('    /// Called by `undo_move`.\n', '''    pub(crate) fn from_scratch(&self, board: &Board) -> i32 {
        let acc = Accumulator::refresh_with::<L>(&self.net, board);
        evaluate_acc(&self.net, &acc, board.side_to_move, board.bb.occ_all().count_ones())
    }

    /// Called by `undo_move`.
''', 1))
sub('evalcache.rs', ('            Some(eval) => eval,\n            None => self.miss(board, key),', '''            Some(eval) => { crate::scan::add(4); crate::scan::check(board, eval, 0); eval }
            None => { crate::scan::add(5); let e = self.miss(board, key); crate::scan::check(board, e, 0); e }''', 1))
sub('search.rs',
    ('            .and_then(|entry| entry.static_eval())\n            .unwrap_or_else(|| engine.eval_cache.eval(board, key))\n    });\n    let corr_eval',
     '            .and_then(|entry| entry.static_eval())\n            .inspect(|&e| crate::scan::check(board, e, 2))\n            .unwrap_or_else(|| engine.eval_cache.eval(board, key))\n    });\n    let corr_eval', 1),
    ('            .and_then(|entry| entry.static_eval())\n            .unwrap_or_else(|| engine.eval_cache.eval(board, key))\n    });\n    // Stand pat',
     '            .and_then(|entry| entry.static_eval())\n            .inspect(|&e| crate::scan::check(board, e, 2))\n            .unwrap_or_else(|| engine.eval_cache.eval(board, key))\n    });\n    // Stand pat', 1),
    ('    // The position is or was on the principal variation (sticky TT bit).\n    let tt_pv', '''    crate::scan::add(10); crate::scan::max(51, ply as u64);
    if depth >= 6 { crate::scan::add(8); if tt_entry.is_some() { crate::scan::add(9); } }
    if let Some(e) = tt_entry {
        crate::scan::add(11);
        if e.depth as i32 >= depth { crate::scan::add(12); }
        if let Some(m) = e.best { crate::scan::add(14); let mut v = Vec::new(); if crate::scan::every() != 0 && search.nodes % 64 == 0 { board.generate_legal_moves(false, &mut v); if !v.contains(&m) { crate::scan::add(15); } } }
    }
    // The position is or was on the principal variation (sticky TT bit).
    let tt_pv''', 1),
    ('                Bound::Exact if entry.mate_fits_clock(board.halfmove_clock) => return tt_score,\n                Bound::Lower if tt_score >= beta && entry.mate_fits_clock(board.halfmove_clock) => return tt_score,\n                Bound::Upper if tt_score <= alpha && entry.mate_fits_clock(board.halfmove_clock) => return tt_score,',
     '                Bound::Exact if entry.mate_fits_clock(board.halfmove_clock) => { crate::scan::add(13); return tt_score }\n                Bound::Lower if tt_score >= beta && entry.mate_fits_clock(board.halfmove_clock) => { crate::scan::add(13); return tt_score }\n                Bound::Upper if tt_score <= alpha && entry.mate_fits_clock(board.halfmove_clock) => { crate::scan::add(13); return tt_score }', 1),
    ('return tt_score.max(floor),', '{ crate::scan::add(18); return tt_score.max(floor) }', 3),
    ('    let alpha_orig = alpha;\n    let tt_entry = engine.tt.probe(key);\n    let mut tt_move = None;\n    if let Some(entry) = tt_entry {\n        tt_move = entry.best;\n        if entry.depth >= 0 {',
     '    let alpha_orig = alpha;\n    let tt_entry = engine.tt.probe(key);\n    crate::scan::add(16); if tt_entry.is_some() { crate::scan::add(17); }\n    let mut tt_move = None;\n    if let Some(entry) = tt_entry {\n        tt_move = entry.best;\n        if entry.depth >= 0 {', 1),
    ('    if ply >= MAX_PLY - 1 {\n        cold_path();', '    if ply >= MAX_PLY - 1 {\n        crate::scan::add(50);', 1))
sub('tt.rs', ('        if replace {\n', '''        {
            use crate::scan::add;
            let (nd, od) = (depth.clamp(0, 254), data_depth(victim_data));
            if same_key {
                add(21);
                if !replace { add(22); }
                else {
                    if od > nd { add(28); }
                    if od > nd + 4 && data_age(victim_data) != current_age { add(29); }
                    if od > nd + 4 && bound == Bound::Exact && data_age(victim_data) == current_age { add(30); }
                    if static_eval.is_none() && unpack_data(victim_data).static_eval().is_some() { add(31); }
                }
            } else if od < 0 { add(20); }
            else if data_age(victim_data) != current_age { add(23); }
            else { add(24); if od > nd { add(25); } if od >= 6 { add(26); } if od > nd + 4 { add(27); } }
        }
        if replace {
''', 1))

# Table under pressure: shadow of evicted keys, fill, and diagnostic replacement variants (TTV).
sub('tt.rs', ('        let replace = !same_key\n', """        if crate::scan::shadow_on() {
            crate::scan::shadow_store(key, depth);
            if !same_key && data_depth(victim_data) >= 0 {
                let i = if depth <= 0 { 60 } else { 65 };
                let od = data_depth(victim_data);
                let j = if data_age(victim_data) != current_age { 0 } else if od == 0 { 1 } else if od <= 3 { 2 } else if od <= 7 { 3 } else { 4 };
                crate::scan::add(i + j);
            }
        }
        // 1: a quiescence entry never evicts a current-search main entry.
        if crate::scan::ttv() == 1 && !same_key && depth <= 0 && data_depth(victim_data) > 0 && data_age(victim_data) == current_age { return; }
        // 2: quiescence stores only into empty slots, old entries or its own key.
        if crate::scan::ttv() == 2 && !same_key && depth <= 0 && data_depth(victim_data) >= 0 && data_age(victim_data) == current_age { return; }
        // 3: a clearly deeper entry of an older search is kept against a non-exact shallow one, as one of this search is.
        if crate::scan::ttv() == 3 && same_key && bound != Bound::Exact && depth.clamp(0, 254) + 4 <= data_depth(victim_data) { return; }
        let replace = !same_key
""", 1),
    ('    pub(crate) fn new_search(&mut self) {', """    /// Permille of slots: this search's main and quiescence entries, older ones.
    pub(crate) fn fill(&self) -> [u64; 3] {
        let age = self.inner.current_age.load(Ordering::Relaxed);
        let (mut c, mut n) = ([0u64; 3], 0u64);
        for b in self.inner.buckets.all().iter().take(20_000) { for s in &b.slots {
            let d = s.data.load(Ordering::Relaxed); n += 1;
            if data_depth(d) < 0 { continue; }
            c[if data_age(d) != age { 2 } else if data_depth(d) > 0 { 0 } else { 1 }] += 1;
        } }
        c.map(|x| x * 1000 / n)
    }

    pub(crate) fn new_search(&mut self) {""", 1))
sub('search.rs', ('    crate::scan::add(10); crate::scan::max(51, ply as u64);\n', """    crate::scan::add(10); crate::scan::max(51, ply as u64);
    if tt_entry.is_none() && crate::scan::shadow_on() { crate::scan::shadow_miss(key, depth); }
""", 1),
    ('    // Exact: every helper has added its last nodes before the join returned.\n', """    if crate::scan::shadow_on() { let f = engine.tt.fill(); crate::scan::addn(80, f[0]); crate::scan::addn(81, f[1]); crate::scan::addn(82, f[2]); crate::scan::add(83); }
    // Exact: every helper has added its last nodes before the join returned.
""", 1))
sub('tt.rs', ('            if check ^ data == key && data_depth(data) >= 0 {\n', """            if check ^ data == key && data_depth(data) >= 0 {
                if crate::scan::shadow_on() || crate::scan::ttv() == 4 {
                    let age = self.inner.current_age.load(Ordering::Relaxed);
                    if data_age(data) != age {
                        crate::scan::add(19);
                        // 4: an entry in use counts as this search's.
                        if crate::scan::ttv() == 4 {
                            let d = data & !((AGE_MASK as u64) << 59) | ((age as u64) << 59);
                            slot.data.store(d, Ordering::Relaxed);
                            slot.key.store(key ^ d, Ordering::Relaxed);
                        }
                    }
                }
""", 1))
# State between moves: CLR bits 1 = quiet/continuation/capture history cleared before each go, 2 = correction
# history, 4 = transposition table, 8 = no halving.
sub('main.rs', ('        self.tt.new_search();\n        self.tick_history_decay();\n', '''        let clr = crate::scan::clr();
        if clr & 4 != 0 { self.tt.clear(); }
        if clr & 2 != 0 { self.corr.clear(); }
        if clr & 1 != 0 {
            self.history = [[[[[0; 64]; 64]; 2]; 2]; 2];
            self.counter_moves = [[[None; 64]; 64]; 2];
            self.continuation_history = [[[0; 64]; 6]; 768];
            self.capture_history = [[[[0; 6]; 64]; 6]; 2];
        }
        self.tt.new_search();
        if clr & 8 == 0 { self.tick_history_decay(); }
''', 1))
# TTV=9: no null move where "not lost" is all that is asked (beta is a mated score).
sub('search.rs', ('    if allow_null && excluded.is_none() && depth >= 3', '    if !(crate::scan::ttv() == 9 && beta <= -(MATE_SCORE - 1000)) && allow_null && excluded.is_none() && depth >= 3', 1))
# TTV=5: an old entry counts as this search's only when it gives a cutoff (its place is then safe, but no shallow store follows).
sub('tt.rs', ('    /// Permille of slots:', """    pub(crate) fn touch(&self, key: u64) {
        if crate::scan::ttv() != 5 { return; }
        let age = self.inner.current_age.load(Ordering::Relaxed);
        for slot in self.bucket(key).slots.iter() {
            let data = slot.data.load(Ordering::Relaxed);
            if slot.key.load(Ordering::Relaxed) ^ data == key && data_depth(data) >= 0 {
                if data_age(data) != age {
                    let d = data & !((AGE_MASK as u64) << 59) | ((age as u64) << 59);
                    slot.data.store(d, Ordering::Relaxed);
                    slot.key.store(key ^ d, Ordering::Relaxed);
                }
                return;
            }
        }
    }

    /// Permille of slots:""", 1))
sub('search.rs', ('{ crate::scan::add(13); return tt_score }', '{ crate::scan::add(13); engine.tt.touch(key); return tt_score }', 3),
    ('{ crate::scan::add(18); return tt_score.max(floor) }', '{ crate::scan::add(18); engine.tt.touch(key); return tt_score.max(floor) }', 3))
