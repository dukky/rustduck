//! Laboratory switches for the thread experiments. Not for merging.
use crate::hugebox::HugeBox;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::Arc;
pub(crate) static SHARE: AtomicI32 = AtomicI32::new(0);
pub(crate) static SKIP: AtomicI32 = AtomicI32::new(0);
pub(crate) static VOTE: AtomicI32 = AtomicI32::new(0);
pub(crate) static POLL: AtomicI32 = AtomicI32::new(2047);
pub(crate) static DEFER: AtomicI32 = AtomicI32::new(0);
pub(crate) static DEFERMODE: AtomicI32 = AtomicI32::new(1);
pub(crate) static LOG: AtomicI32 = AtomicI32::new(0);
pub(crate) fn share(bit: i32) -> bool { SHARE.load(Relaxed) & bit != 0 }
pub(crate) fn get(a: &AtomicI32) -> i32 { a.load(Relaxed) }
pub(crate) fn set(n: &str, v: i32) -> bool {
    let a = match n { "smpshare" => &SHARE, "smpskip" => &SKIP, "smpvote" => &VOTE, "smppoll" => &POLL, "smplog" => &LOG, "smpdefer" => &DEFER, "smpdefermode" => &DEFERMODE, _ => return false };
    a.store(v, Relaxed);
    true
}
/// A table that threads may share (prototype: racy plain access).
pub(crate) struct Tab<T> { ptr: *mut T, own: Arc<HugeBox<T>> }
unsafe impl<T: Send> Send for Tab<T> {}
unsafe impl<T: Sync> Sync for Tab<T> {}
impl<T: Copy> Tab<T> {
    pub(crate) fn wrap(own: HugeBox<T>) -> Self { let own = Arc::new(own); Self { ptr: &**own as *const T as *mut T, own } }
    pub(crate) fn zeroed() -> Self { Self::wrap(unsafe { HugeBox::zeroed() }) }
    pub(crate) fn dup(&self, bit: i32) -> Self {
        if share(bit) { Self { ptr: self.ptr, own: self.own.clone() } } else { Self::wrap((*self.own).clone()) }
    }
}
impl<T> std::ops::Deref for Tab<T> { type Target = T; #[inline(always)] fn deref(&self) -> &T { unsafe { &*self.ptr } } }
impl<T> std::ops::DerefMut for Tab<T> { #[inline(always)] fn deref_mut(&mut self) -> &mut T { unsafe { &mut *self.ptr } } }

/// Moves being searched now by some thread (0 = free slot): the simplified
/// ABDADA idea (T. Kerrigan, 2017, after J.-C. Weill's ABDADA, 1996).
static BUSY: [std::sync::atomic::AtomicU64; 1 << 15] = [const { std::sync::atomic::AtomicU64::new(0) }; 1 << 15];
#[inline(always)]
pub(crate) fn busy_sig(child: u64, depth: i32) -> u64 {
    if get(&DEFERMODE) & 1 != 0 { child ^ (depth as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) } else { child }
}
#[inline(always)]
pub(crate) fn busy(sig: u64) -> bool { BUSY[sig as usize & 0x7fff].load(Relaxed) == sig }
#[inline(always)]
pub(crate) fn mark(sig: u64) { let s = &BUSY[sig as usize & 0x7fff]; if s.load(Relaxed) == 0 { s.store(sig, Relaxed) } }
#[inline(always)]
pub(crate) fn unmark(sig: u64) { let s = &BUSY[sig as usize & 0x7fff]; if s.load(Relaxed) == sig { s.store(0, Relaxed) } }
