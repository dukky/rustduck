//! Diagnostic only, never for merging: one variant per build, chosen by the
//! DIAG environment variable at compile time.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
const fn is(name: &str) -> bool {
    match option_env!("DIAG") {
        None => false,
        Some(v) => {
            let (a, b) = (v.as_bytes(), name.as_bytes());
            if a.len() != b.len() { return false; }
            let mut i = 0;
            while i < a.len() { if a[i] != b[i] { return false; } i += 1; }
            true
        }
    }
}
/// Count events.
pub(crate) const CNT: bool = is("cnt");
/// Do one part twice: what the second time costs is about what the part costs.
pub(crate) const TWICE_SEE: bool = is("see");
pub(crate) const TWICE_SEE_GE: bool = is("seege");
pub(crate) const TWICE_SCORE: bool = is("score");
pub(crate) const TWICE_FIRST: bool = is("first");
pub(crate) const TWICE_SCAN: bool = is("scan");

pub(crate) const NAMES: [&str; 48] = [
    "nodes_main", "nodes_qs", "pick_main", "pick_singular", "pick_probcut", "pick_qs", "pick_evasion", "-",
    "see_main", "see_singular", "see_probcut", "see_qs", "see_evasion", "-", "-", "-",
    "main_no_recapture", "main_map_says_so", "main_sign_trivial", "main_same_square_as_earlier", "main_pawn_guard_lost", "-", "-", "-",
    "qs_no_recapture", "qs_sign_trivial", "qs_same_square_as_earlier", "qs_good", "qs_good_taken", "qs_exact_needed", "-", "-",
    "main_see_never_looked_at", "main_good", "main_good_taken", "main_exact_needed", "main_bad", "main_bad_when_stage_reached", "-", "-",
    "ge_probcut", "ge_quiet_safe", "ge_quiet", "ge_quiet_pruned", "ge_badcap", "ge_badcap_pruned", "ge_qs_tt", "ge_early_out",
];
pub(crate) const NAMES2: [&str; 12] = [
    "quiets_listed", "pickers_with_quiets", "score_calls", "quiets_scored", "first_from_priority", "first_from_rest", "quiets_taken", "scans", "scan_blocks", "first_blocks", "peeks", "see_steps",
];
pub(crate) static C: [AtomicU64; 64] = [const { AtomicU64::new(0) }; 64];
pub(crate) static SITE: AtomicU64 = AtomicU64::new(0);
#[inline(always)]
pub(crate) fn add(i: usize, n: usize) {
    if CNT { C[i].store(C[i].load(Relaxed) + n as u64, Relaxed); }
}
#[inline(always)]
pub(crate) fn site(i: u64) {
    if CNT { SITE.store(i, Relaxed); }
}
pub(crate) fn dump() {
    if CNT {
        for (i, n) in NAMES.iter().chain(NAMES2.iter()).enumerate() {
            if *n != "-" { println!("CNT {n} {}", C[i].load(Relaxed)); }
        }
    }
}
