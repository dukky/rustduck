"""pilot.patch.py SRC: main with the pilot of part B (research build only; without an 'so' command it plays as main).
Before `go nodes N`: "so CLASS INDEX ARM SEED". CLASS 0-3 = remaining depth 3-4, 5-6, 7-8, 9 and more; ARM 0 default, 1 cut, 2 full, 3 the default search done twice (touches the tables, decides nothing), 9 count only. SEED: disturbance of the evaluation from the decision on."""
import sys
S = sys.argv[1]
def sub(f, *ps):
    s = open(S + f).read()
    for a, b in ps: assert s.count(a) == 1, (f, a, s.count(a)); s = s.replace(a, b)
    open(S + f, 'w').write(s)
sub('/src/evalcache.rs', ("        if let Ok(e) = i16::try_from(eval) {", """        let s = crate::so::NOISE.load(std::sync::atomic::Ordering::Relaxed);
        let eval = if s == 0 { eval } else { eval + ((key ^ s.wrapping_mul(0xD6E8_FEB8_6659_FD93)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as i32 % 3 - 1 };
        if let Ok(e) = i16::try_from(eval) {"""))
open(S + '/src/so.rs', 'w').write("""//! The pilot of docs/bet-second-opinion-2026-12-31.md, part B: one late move of one search is treated otherwise.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
pub(crate) static NOISE: AtomicU64 = AtomicU64::new(0);
static ON: AtomicU64 = AtomicU64::new(0);
static WANT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
static SEEN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
pub(crate) fn command(cmd: &str) {
    let v: Vec<u64> = cmd.split_whitespace().skip(1).filter_map(|t| t.parse().ok()).collect();
    ON.store(1, Relaxed);
    NOISE.store(0, Relaxed);
    for (w, x) in WANT.iter().zip(&v) { w.store(*x, Relaxed); }
    for s in &SEEN { s.store(0, Relaxed); }
}
/// The arm for this move, if it is the chosen one.
#[inline(always)]
pub(crate) fn at(depth: i32) -> Option<u64> {
    if ON.load(Relaxed) == 0 { return None; }
    let c = ((depth - 3) / 2).clamp(0, 3) as usize;
    let i = SEEN[c].load(Relaxed);
    SEEN[c].store(i + 1, Relaxed);
    if WANT[2].load(Relaxed) == 9 || WANT[0].load(Relaxed) != c as u64 || WANT[1].load(Relaxed) != i { return None; }
    NOISE.store(WANT[3].load(Relaxed), Relaxed);
    Some(WANT[2].load(Relaxed))
}
pub(crate) fn report() {
    if ON.load(Relaxed) != 0 { println!("info string socount {} {} {} {}", SEEN[0].load(Relaxed), SEEN[1].load(Relaxed), SEEN[2].load(Relaxed), SEEN[3].load(Relaxed)); }
}
""")
sub('/src/main.rs', ("mod search;", "mod search;\nmod so;"), ("""        if cmd == "ucinewgame" {""", """        if cmd.starts_with("so ") {
            so::command(cmd);
            continue;
        }
        if cmd == "ucinewgame" {"""))
sub('/src/search.rs', ("            let reduced = reduction > 0;\n", """            let mut reduction = reduction;
            if quiet && !in_check && beta - alpha <= 1 && depth >= 3 && idx >= engine.search_params.lmr_min_move_index {
                if let Some(arm) = crate::so::at(depth) {
                    println!("info string sofire {depth} {ply} {idx} {reduction} {} {} {} {} {}", cut_node as i32, improving as i32,
                        static_eval.map_or(0, |se| se - alpha), quiet_history + quiet_continuation, search.nodes);
                    if arm == 1 {
                        rep_stack.pop();
                        board.undo_move(mv, undo);
                        continue;
                    }
                    if arm == 2 { reduction = 0; }
                    if arm == 3 {
                        negamax(board, (depth - 1 - reduction).max(0), -alpha - 1, -alpha, ply + 1, search, engine, rep_stack, child_key, Some(mv), true, Some(gives_check), reduction > 0 || !cut_node);
                    }
                }
            }
            let reduced = reduction > 0;
"""), ("    LAST_SEARCH_SCORE.with(|s| s.set(best_score));\n", "    crate::so::report();\n    LAST_SEARCH_SCORE.with(|s| s.set(best_score));\n"))
