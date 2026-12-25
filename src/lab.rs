//! Laboratory switches for the thread experiments. Not for merging.
use crate::hugebox::HugeBox;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::Arc;
pub(crate) static SHARE: AtomicI32 = AtomicI32::new(0);
pub(crate) static SKIP: AtomicI32 = AtomicI32::new(0);
pub(crate) static VOTE: AtomicI32 = AtomicI32::new(0);
pub(crate) static POLL: AtomicI32 = AtomicI32::new(2047);
pub(crate) static LOG: AtomicI32 = AtomicI32::new(0);
pub(crate) fn share(bit: i32) -> bool { SHARE.load(Relaxed) & bit != 0 }
pub(crate) fn get(a: &AtomicI32) -> i32 { a.load(Relaxed) }
pub(crate) fn set(n: &str, v: i32) -> bool {
    let a = match n { "smpshare" => &SHARE, "smpskip" => &SKIP, "smpvote" => &VOTE, "smppoll" => &POLL, "smplog" => &LOG, _ => return false };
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
