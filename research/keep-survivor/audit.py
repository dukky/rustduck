# audit.py : counters for the keep rule (build only, never committed as source). In one of 16 nodes of depth 2-3 every pruned quiet is asked about
# without acting; counts nodes where the ungated rule would keep a move, where the gated one would, and whether it is the same move.
def sub(f,pairs):
    s=open(f).read()
    for a,b,n in pairs:
        assert s.count(a)==n,(f,s.count(a),a[:90]); s=s.replace(a,b)
    open(f,'w').write(s)
sub('src/keep.rs',[('use super::*;\nuse crate::bitboard','use super::*;\npub(super) static C: [AtomicU64; 12] = [const { AtomicU64::new(0) }; 12];\npub(super) fn c(i: usize, n: u64) { C[i].fetch_add(n, Ordering::Relaxed); }\nuse crate::bitboard',1),
('    let Some(p) = board.squares[mv.from() as usize] else { return false };\n    let undo','    c(5, 1);\n    let n0 = search.nodes;\n    let Some(p) = board.squares[mv.from() as usize] else { return false };\n    let undo',1),
('    board.undo_move(mv, undo);\n    yes','    board.undo_move(mv, undo);\n    c(6, yes as u64);\n    c(7, search.nodes - n0);\n    yes',1)])
s=open('src/keep.rs').read(); i=s.index('#[cfg(test)]'); s=s[:i]+'''/// (first survivor, first survivor that the gate lets through) of an audited node.
#[allow(clippy::too_many_arguments)]
pub(super) fn audit(board: &mut Board, search: &mut Search, engine: &mut EngineState, rep: &mut Vec<u64>, key: u64, mv: Move, alpha: i32, ply: usize, se: i32, maps: &ThreatMaps, seen: &mut (Option<Move>, bool)) {
    let g = needed(Some(se), alpha).is_some_and(|need| gate(board, engine, maps, key, mv, need, alpha));
    let (n, saved) = (search.nodes, engine.gains); let old: Vec<u64> = C.iter().map(|x| x.load(Ordering::Relaxed)).collect();
    let u = survives(board, search, engine, rep, key, mv, alpha, ply, se);
    if !search.stop { search.nodes = n; } engine.gains = saved; for i in 5..8 { C[i].store(old[i], Ordering::Relaxed); }
    c(8, 1); c(9, g as u64);
    if u { if seen.0.is_none() { seen.0 = Some(mv); c(1, 1); c(10, (alpha - se).max(0) as u64); if g { c(11, (alpha - se).max(0) as u64); c(4, 1); } }
        if g && !seen.1 { seen.1 = true; c(2, 1); c(3, (seen.0 == Some(mv)) as u64); } }
}
'''+s[i:]; open('src/keep.rs','w').write(s)
s=open('src/search.rs').read()
def one(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a[:90]); s=s.replace(a,b)
one('    let mut sifted = false;\n','    let auditing = !in_check && beta - alpha <= 1 && keep::DEPTHS.contains(&depth) && excluded.is_none() && (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) % 16 == 0;\n    let mut seen = (None, false);\n    let mut sifted = auditing;\n')
one('                if let (Some(need), Some(se)) = (keep_need, static_eval) {\n                    let maps = picker.maps;\n','                if let (true, Some(se)) = (auditing, static_eval) {\n                    let maps = picker.maps;\n                    keep::audit(board, search, engine, rep_stack, key, mv, alpha, ply, se, &maps, &mut seen);\n                    if search.stop { return 0; }\n                    continue;\n                }\n                if let (Some(need), Some(se)) = (keep_need, static_eval) {\n                    let maps = picker.maps;\n')
one('                if !ci.gives_check(board, mv) {\n                    if let (Some(need), Some(se))','                if !ci.gives_check(board, mv) {\n                    if let (true, Some(se)) = (auditing, static_eval) {\n                        let maps = picker.maps;\n                        keep::audit(board, search, engine, rep_stack, key, mv, alpha, ply, se, &maps, &mut seen);\n                        if search.stop { return 0; }\n                    } else if let (Some(need), Some(se))')
RET='                    if futile_node {\n                        futile_node = false;'
if s.count(RET)==1: one(RET,'                    if futile_node && !auditing {\n                        futile_node = false;')
else: one('                    if futile_node && keep_need.is_none() {','                    if futile_node && keep_need.is_none() && !auditing {')
one('    LAST_SEARCH_SCORE.with(|s| s.set(best_score));\n','    eprintln!("K {}", keep::C.iter().map(|x| x.load(Ordering::Relaxed).to_string()).collect::<Vec<_>>().join(" "));\n    LAST_SEARCH_SCORE.with(|s| s.set(best_score));\n')
open('src/search.rs','w').write(s)
