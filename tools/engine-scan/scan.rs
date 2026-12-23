//! Counters for the engine scan (applied by tools/engine-scan/instrument.py; never on main).
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
pub(crate) const N: usize = 96;
#[allow(clippy::declare_interior_mutable_const)]
const Z: AtomicU64 = AtomicU64::new(0);
static C: [AtomicU64; N] = [Z; N];
pub(crate) const NAMES: [&str; N] = {
    let mut n = [""; N];
    n[0] = "eval_checked"; n[1] = "eval_wrong"; n[2] = "ttse_checked"; n[3] = "ttse_wrong"; n[4] = "eval_hit"; n[5] = "eval_miss";
    n[6] = "eval_big"; n[7] = "null_eval_checked";
    n[10] = "nm_probe"; n[11] = "nm_hit"; n[12] = "nm_hit_deep"; n[13] = "nm_cut"; n[14] = "nm_hit_move"; n[15] = "ttmove_illegal";
    n[16] = "qs_probe"; n[17] = "qs_hit"; n[18] = "qs_cut"; n[19] = "hit_old_age"; n[8] = "nm_probe_d6"; n[9] = "nm_hit_d6";
    n[20] = "st_empty"; n[21] = "st_same"; n[22] = "st_kept"; n[23] = "st_evict_old"; n[24] = "st_evict_cur"; n[25] = "st_evict_cur_deeper";
    n[26] = "st_evict_cur_d6"; n[27] = "st_evict_cur_deeper_by4"; n[28] = "st_same_lost_deeper"; n[29] = "st_same_old_deeper_4"; n[30] = "st_same_bound_exact_shallow";
    n[31] = "st_same_lost_eval"; n[32] = "st_same_mate";
    n[40] = "clock_checks"; n[41] = "clock_gap_max_nodes"; n[42] = "alloc_calls"; n[43]="alloc_bytes";
    n[50] = "ply_limit"; n[51] = "max_ply";
    n[60] = "qs_evicts_old"; n[61] = "qs_evicts_d0"; n[62] = "qs_evicts_d1_3"; n[63] = "qs_evicts_d4_7"; n[64] = "qs_evicts_d8up";
    n[65] = "nm_evicts_old"; n[66] = "nm_evicts_d0"; n[67] = "nm_evicts_d1_3"; n[68] = "nm_evicts_d4_7"; n[69] = "nm_evicts_d8up";
    n[70] = "miss_d1_3"; n[71] = "miss_d4_7"; n[72] = "miss_d8up"; n[73] = "lost_d1_3"; n[74] = "lost_d4_7"; n[75] = "lost_d8up";
    n[76] = "lostcut_d1_3"; n[77] = "lostcut_d4_7"; n[78] = "lostcut_d8up";
    n[80] = "fill_main"; n[81] = "fill_qs"; n[82] = "fill_old"; n[83] = "fill_n";
    n
};
#[inline(always)]
pub(crate) fn add(i: usize) { C[i].fetch_add(1, Relaxed); }
#[inline(always)]
pub(crate) fn addn(i: usize, n: u64) { C[i].fetch_add(n, Relaxed); }
#[inline(always)]
pub(crate) fn max(i: usize, n: u64) { C[i].fetch_max(n, Relaxed); }
pub(crate) fn get(i: usize) -> u64 { C[i].load(Relaxed) }
pub(crate) fn dump() {
    let mut s = String::from("info string scan");
    for i in 0..N { if !NAMES[i].is_empty() { s += &format!(" {}={}", NAMES[i], C[i].swap(0, Relaxed)); } }
    println!("{s}");
}
pub(crate) fn every() -> u64 {
    static E: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *E.get_or_init(|| std::env::var("SCAN_EVERY").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}
static T: AtomicU64 = AtomicU64::new(0);
/// Compare `got` (a cached or incremental eval) with one from a full refresh.
pub(crate) fn check(board: &crate::Board, got: i32, slot: usize) {
    let e = every();
    if e == 0 || T.fetch_add(1, Relaxed) % e != 0 { return; }
    let Some(st) = board.nnue.as_deref() else { return };
    let want = st.from_scratch(board) / crate::eval::NNUE_EVAL_DIV;
    add(slot);
    if got.abs() > 3000 { add(6); }
    if got != want { add(slot + 1); if get(slot + 1) < 5 { println!("info string scan WRONG slot {slot} got {got} want {want}"); } }
}
pub(crate) struct Counting;
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 { add(42); addn(43, l.size() as u64); unsafe { std::alloc::System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) { unsafe { std::alloc::System.dealloc(p, l) } }
}

/// Remembers the depth of the latest store of 2^24 keys, evicted from the real table or not.
fn shadow() -> &'static Vec<AtomicU64> {
    static S: std::sync::OnceLock<Vec<AtomicU64>> = std::sync::OnceLock::new();
    S.get_or_init(|| (0..1usize << 25).map(|_| AtomicU64::new(0)).collect())
}
fn env(n: &str) -> u64 { std::env::var(n).ok().and_then(|v| v.parse().ok()).unwrap_or(0) }
#[inline(always)]
pub(crate) fn shadow_on() -> bool { static E: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *E.get_or_init(|| env("SCAN_SHADOW") != 0) }
#[inline(always)]
pub(crate) fn ttv() -> u64 { static E: std::sync::OnceLock<u64> = std::sync::OnceLock::new(); *E.get_or_init(|| env("TTV")) }
pub(crate) fn shadow_store(key: u64, depth: i32) {
    let s = &shadow()[(key >> 20) as usize & ((1 << 25) - 1)];
    s.store(key & !0xff | (depth.clamp(0, 200) as u64 + 1), Relaxed);
}
pub(crate) fn shadow_miss(key: u64, depth: i32) {
    let j = if depth <= 3 { 0 } else if depth <= 7 { 1 } else { 2 };
    add(70 + j);
    let v = shadow()[(key >> 20) as usize & ((1 << 25) - 1)].load(Relaxed);
    if v & !0xff == key & !0xff && v & 0xff != 0 { add(73 + j); if (v & 0xff) as i32 - 1 >= depth { add(76 + j); } }
}
#[inline(always)]
pub(crate) fn clr() -> u64 { static E: std::sync::OnceLock<u64> = std::sync::OnceLock::new(); *E.get_or_init(|| env("CLR")) }
