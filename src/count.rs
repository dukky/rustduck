//! Counting build (branch count-waste): not for play.
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Mutex;

pub(crate) struct Counter { name: &'static str, n: AtomicU64, reg: AtomicBool }
static ALL: Mutex<Vec<&'static Counter>> = Mutex::new(Vec::new());
impl Counter {
    pub(crate) const fn new(name: &'static str) -> Self { Self { name, n: AtomicU64::new(0), reg: AtomicBool::new(false) } }
    pub(crate) fn add(&'static self, k: u64) {
        if !self.reg.swap(true, Relaxed) { ALL.lock().unwrap().push(self); }
        self.n.fetch_add(k, Relaxed);
    }
}
#[macro_export]
macro_rules! cnt {
    ($name:expr) => { $crate::cnt!($name, 1) };
    ($name:expr, $k:expr) => {{ static C: $crate::count::Counter = $crate::count::Counter::new($name); C.add($k as u64); }};
}
pub(crate) fn dump() {
    let mut m = std::collections::BTreeMap::new();
    for c in ALL.lock().unwrap().iter() { *m.entry(c.name).or_insert(0u64) += c.n.load(Relaxed); }
    for (k, v) in m { println!("CNT {k} {v}"); }
}
/// How the last node returned.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Exit { Draw, TtCut, StandPat, Razor, Rfp, Null, Probcut, NoMoves, Main, Other }
/// Who asked for an eval.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Why { Main, Qs, LmrChild, Root }
thread_local! {
    pub(crate) static EXIT: Cell<Exit> = const { Cell::new(Exit::Other) };
    pub(crate) static WHY: Cell<Why> = const { Cell::new(Why::Root) };
    pub(crate) static NET: Cell<u64> = const { Cell::new(0) };
    pub(crate) static SEEN: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    pub(crate) static GEN: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    pub(crate) static CHILD_TT: Cell<bool> = const { Cell::new(false) };
}
pub(crate) fn exit(e: Exit) { EXIT.set(e); }
pub(crate) fn net_eval(key: u64) {
    NET.set(NET.get() + 1);
    match WHY.get() { Why::Main => cnt!("net.by.main"), Why::Qs => cnt!("net.by.qs"), Why::LmrChild => cnt!("net.by.lmrchild"), Why::Root => cnt!("net.by.root") }
    if !SEEN.with_borrow_mut(|s| s.insert(key)) { cnt!("net.repeat_after_eviction"); }
}
pub(crate) fn new_game() { SEEN.with_borrow_mut(|s| s.clear()); }
pub(crate) fn new_go() { GEN.with_borrow_mut(|s| s.clear()); }
pub(crate) fn main_gen(key: u64) { if !GEN.with_borrow_mut(|s| s.insert(key)) { cnt!("main.gen_same_position_again_this_search"); } }
/// The child that was just made has returned.
pub(crate) fn child_done(kind: &'static str) {
    let e = EXIT.get();
    if kind == "main" {
        match e { Exit::Draw => cnt!("make.main.child_draw"), Exit::TtCut => cnt!("make.main.child_ttcut"), Exit::StandPat => cnt!("make.main.child_standpat"),
            Exit::Razor => cnt!("make.main.child_razor"), Exit::Rfp => cnt!("make.main.child_rfp"), Exit::Null => cnt!("make.main.child_null"), Exit::Probcut => cnt!("make.main.child_probcut"),
            Exit::NoMoves => cnt!("make.main.child_nomoves"), Exit::Main => cnt!("make.main.child_searched"), Exit::Other => cnt!("make.main.child_other") }
    } else {
        match e { Exit::Draw => cnt!("make.qs.child_draw"), Exit::TtCut => cnt!("make.qs.child_ttcut"), Exit::StandPat => cnt!("make.qs.child_standpat"),
            Exit::NoMoves => cnt!("make.qs.child_nomoves"), _ => cnt!("make.qs.child_searched") }
    }
}

thread_local! { static PLACE: RefCell<HashSet<u64>> = RefCell::new(HashSet::new()); }
/// Net evals of a piece placement (and side) that was evaluated before, under any key.
pub(crate) fn placement(b: &crate::Board) {
    let mut h = if b.side_to_move == crate::Color::White { 1u64 } else { 2 };
    for c in 0..2 { for k in 0..6 { h = (h.rotate_left(23) ^ b.bb.pieces[c][k]).wrapping_mul(0x9e37_79b9_7f4a_7c15); h ^= h >> 31; } }
    if !PLACE.with_borrow_mut(|s| s.insert(h)) { cnt!("net.same_placement_seen"); }
    if b.castling != 0 { cnt!("net.with_castling_rights"); }
}
pub(crate) fn new_game2() { PLACE.with_borrow_mut(|s| s.clear()); }
