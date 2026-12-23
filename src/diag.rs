//! Counters for the search-growth study (diagnostic branch, one thread).
#![allow(static_mut_refs)]
pub(crate) const NULL: u32 = 1;
pub(crate) const SE: u32 = 2;
pub(crate) const PC: u32 = 4;
pub(crate) const EXT: u32 = 8;
pub(crate) const RED: u32 = 16;
pub(crate) const RES: u32 = 32;
pub(crate) const PVR: u32 = 64;
pub(crate) const CHK: u32 = 128;
pub(crate) const ROOT1: u32 = 256;
pub(crate) struct D {
    pub(crate) mask: u32,
    pub(crate) any: [u64; 512],
    pub(crate) qs: u64,
    // [type pv/cut/all][depth] nodes entering negamax_body past qsearch
    pub(crate) ty: [[u64; 32]; 3],
    // [depth][bucket of move index 0-1..3,4-7,8-15,16+]: scouts, beat alpha reduced, beat alpha after full
    pub(crate) lmr: [[[u64; 5]; 4]; 32],
    // table state at depth >= 4 null-window nodes: none, moveless, shallower by 1,2,3-4,5+, deep enough but wrong side
    pub(crate) tt: [[u64; 8]; 32],
}
pub(crate) static mut G: D = D { mask: 0, any: [0; 512], qs: 0, ty: [[0; 32]; 3], lmr: [[[0; 5]; 4]; 32], tt: [[0; 8]; 32] };
#[inline(always)]
pub(crate) fn g() -> &'static mut D { unsafe { &mut G } }
#[inline(always)]
pub(crate) fn on(b: u32) -> u32 { let m = g().mask; g().mask |= b; m }
#[inline(always)]
pub(crate) fn off(m: u32) { g().mask = m; }
pub(crate) fn clear() { unsafe { G = D { mask: 0, any: [0; 512], qs: 0, ty: [[0; 32]; 3], lmr: [[[0; 5]; 4]; 32], tt: [[0; 8]; 32] } } }
pub(crate) fn dump() {
    let d = g();
    println!("DIAG {{\"any\":{:?},\"qs\":{},\"ty\":{:?},\"lmr\":{:?},\"tt\":{:?}}}", d.any, d.qs, d.ty, d.lmr, d.tt);
}
