//! Zeroed heap buffers for big randomly-accessed tables (the TT; the NNUE
//! feature transformer measured no gain at 12.6 MB, where the L2 TLB still
//! covers its hot rows). Buffers of 2 MB or more start on a 2 MB boundary
//! and, on Linux, are `madvise(MADV_HUGEPAGE)`'d *before* they are first
//! written, so transparent huge pages back them when the system allows it
//! (`/sys/kernel/mm/transparent_hugepage/enabled` = `[madvise]`, the common
//! default, or `[always]`). With 4 KB pages nearly every TT probe misses the
//! TLB. Pure performance: contents and lookups are unchanged, and a refused
//! hint (THP off, no free huge pages, other OS) just leaves 4 KB pages.
//! Pages refused at first are asked for again (`collapse_huge`).
//!
//! On Windows the same buffers are taken from `VirtualAlloc(MEM_LARGE_PAGES)`
//! when the user holds the "Lock pages in memory" right (enabled for the
//! process on first use); without it, or when no large pages are free, they
//! fall back silently to the normal heap. `isready` reports which, once per
//! change, as an `info string`.

use std::alloc::{alloc, dealloc, handle_alloc_error, Layout};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU8, Ordering};

const HUGE: usize = 2 << 20;

pub(crate) struct HugeBuf<T> {
    ptr: NonNull<T>,
    len: usize,
    layout: Layout,
    /// Allocated with `VirtualAlloc(MEM_LARGE_PAGES)` (Windows), not the heap.
    large: bool,
}

/// Large-page state of the latest buffer of 2 MB or more: 0 none yet,
/// 1 large pages, 2 no privilege (or not Windows), 3 none free.
static STATE: AtomicU8 = AtomicU8::new(0);
static REPORTED: AtomicU8 = AtomicU8::new(0);

/// A line for `info string` when the large-page state changed since the last
/// call (Windows only: elsewhere the kernel decides and nothing is reported).
pub(crate) fn report_change() -> Option<&'static str> {
    if !cfg!(windows) {
        return None;
    }
    let s = STATE.load(Ordering::Relaxed);
    if s == 0 || REPORTED.swap(s, Ordering::Relaxed) == s {
        return None;
    }
    Some(match s {
        1 => "large pages: on",
        2 => "large pages: off (grant \"Lock pages in memory\" to enable)",
        _ => "large pages: off (none free; using normal pages)",
    })
}

// SAFETY: HugeBuf owns its elements like a Box<[T]>.
unsafe impl<T: Send> Send for HugeBuf<T> {}
// SAFETY: as above; shared access only hands out &[T].
unsafe impl<T: Sync> Sync for HugeBuf<T> {}

impl<T> HugeBuf<T> {
    /// `len` zeroed elements.
    ///
    /// # Safety
    /// The all-zero bit pattern must be a valid `T`.
    pub(crate) unsafe fn zeroed(len: usize) -> Self {
        let bytes = (len * std::mem::size_of::<T>()).max(1);
        let align = if bytes >= HUGE { HUGE } else { std::mem::align_of::<T>().max(64) };
        let layout = Layout::from_size_align(bytes, align).expect("buffer too large");
        if bytes >= HUGE {
            if let Some(p) = large_alloc(bytes) {
                // Zero-filled by the OS.
                return Self { ptr: NonNull::new(p as *mut T).unwrap(), len, layout, large: true };
            }
        }
        // SAFETY: `layout` has nonzero size.
        let p = unsafe { alloc(layout) };
        if p.is_null() {
            handle_alloc_error(layout);
        }
        // Not alloc_zeroed: for this alignment it zero-fills with memset,
        // which would fault the pages in (as 4 KB pages) before the advice.
        if bytes >= HUGE {
            advise_huge(p, bytes);
        }
        // SAFETY: `p` is valid for `bytes` writes.
        unsafe { std::ptr::write_bytes(p, 0, bytes) };
        if bytes >= HUGE {
            collapse_huge(p, bytes);
        }
        Self { ptr: NonNull::new(p as *mut T).unwrap(), len, layout, large: false }
    }
}

impl<T: Copy> Clone for HugeBuf<T> {
    fn clone(&self) -> Self {
        // SAFETY: a HugeBuf<T> only exists through `zeroed`, whose caller
        // vouched that all-zero is a valid T.
        let mut b = unsafe { Self::zeroed(self.len) };
        b.copy_from_slice(self);
        b
    }
}

impl<T> Drop for HugeBuf<T> {
    fn drop(&mut self) {
        // SAFETY: allocated in `zeroed` with this layout; elements are dropped
        // first (no-op for the plain-data types used here).
        unsafe {
            std::ptr::drop_in_place(std::ptr::slice_from_raw_parts_mut(self.ptr.as_ptr(), self.len));
            if self.large {
                large_free(self.ptr.as_ptr() as *mut u8);
            } else {
                dealloc(self.ptr.as_ptr() as *mut u8, self.layout);
            }
        }
    }
}

impl<T> std::ops::Deref for HugeBuf<T> {
    type Target = [T];
    #[inline(always)]
    fn deref(&self) -> &[T] {
        // SAFETY: `len` initialised elements live at `ptr`.
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }
}

impl<T> std::ops::DerefMut for HugeBuf<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: as in `deref`, and `&mut self` is exclusive.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }
}

/// A `HugeBuf` indexed by the low bits of a hash key. The length is a power
/// of two and never changes, so lookups need no bounds check.
pub(crate) struct HashTable<T> {
    buf: HugeBuf<T>,
    mask: usize,
}

impl<T> HashTable<T> {
    /// `len` zeroed elements; `len` must be a power of two.
    ///
    /// # Safety
    /// The all-zero bit pattern must be a valid `T`.
    pub(crate) unsafe fn zeroed(len: usize) -> Self {
        assert!(len.is_power_of_two());
        // SAFETY: passed on to the caller.
        Self { buf: unsafe { HugeBuf::zeroed(len) }, mask: len - 1 }
    }

    /// The element `key` maps to.
    #[inline(always)]
    pub(crate) fn at(&self, key: u64) -> &T {
        // SAFETY: `mask` is `buf.len() - 1` (`zeroed`; both fields are
        // private and never change), so the masked index is in bounds.
        unsafe { self.buf.get_unchecked(key as usize & self.mask) }
    }

    #[inline(always)]
    pub(crate) fn at_mut(&mut self, key: u64) -> &mut T {
        // SAFETY: as in `at`.
        unsafe { self.buf.get_unchecked_mut(key as usize & self.mask) }
    }

    pub(crate) fn all(&self) -> &[T] {
        &self.buf
    }

    pub(crate) fn all_mut(&mut self) -> &mut [T] {
        &mut self.buf
    }
}

#[cfg(target_os = "linux")]
extern "C" {
    fn madvise(addr: *mut std::ffi::c_void, len: usize, advice: i32) -> i32;
}

#[cfg(target_os = "linux")]
fn small_pages(bytes: usize) -> bool {
    // Diagnostic: RUSTDUCK_SMALL names buffers to keep on 4 KB pages.
    let kind = match bytes >> 20 { 200.. => 't', 40..=199 => 'n', 32..=39 => 'e', _ => 'o' };
    std::env::var("RUSTDUCK_SMALL").is_ok_and(|v| v.contains(kind))
}

#[cfg(target_os = "linux")]
fn advise_huge(ptr: *mut u8, bytes: usize) {
    if small_pages(bytes) {
        return;
    }
    const MADV_HUGEPAGE: i32 = 14;
    // SAFETY: [ptr, ptr + bytes) is a live allocation starting on a 2 MB
    // boundary (the advised range is rounded down into it); madvise only
    // changes paging policy and failure is harmless.
    unsafe {
        madvise(ptr as *mut std::ffi::c_void, bytes / HUGE * HUGE, MADV_HUGEPAGE);
    }
}

/// Ask again for the 2 MB pages the first write did not get. When other
/// programs' file cache has fragmented the memory, the kernel often gives
/// 4 KB pages at first, but finds more 2 MB ones when asked again
/// (`MADV_COLLAPSE`, Linux 6.1; older kernels refuse and nothing changes).
/// Contents are kept. Off when the system has huge pages set to `never`.
#[cfg(target_os = "linux")]
fn collapse_huge(ptr: *mut u8, bytes: usize) {
    if small_pages(bytes) {
        return;
    }
    if std::env::var("RUSTDUCK_SMALL").is_ok_and(|v| v.contains('?')) {
        eprintln!("buffer {} MB", bytes >> 20);
    }
    const MADV_COLLAPSE: i32 = 25;
    const EINVAL: i32 = 22;
    const PASSES: usize = 6;
    let collapse = |start: usize, len: usize| {
        // SAFETY: the range is whole 2 MB pages of a live allocation that
        // starts on a 2 MB boundary; the call keeps the contents, and
        // failure is harmless.
        let r = unsafe { madvise(ptr.add(start) as *mut std::ffi::c_void, len, MADV_COLLAPSE) };
        if r == 0 { Ok(()) } else { Err(std::io::Error::last_os_error().raw_os_error()) }
    };
    let never = std::fs::read_to_string("/sys/kernel/mm/transparent_hugepage/enabled")
        .map_or(true, |s| s.contains("[never]"));
    let pages = bytes / HUGE;
    // One call when every page is large already, the usual case.
    if never || matches!(collapse(0, pages * HUGE), Ok(()) | Err(Some(EINVAL))) {
        return;
    }
    // A failed call stops at its first refusal, so go page by page, and
    // again for as long as that helps.
    let mut missing = pages;
    for _ in 0..PASSES {
        let left = (0..pages).filter(|&i| collapse(i * HUGE, HUGE).is_err()).count();
        if left == 0 || left == missing {
            return;
        }
        missing = left;
    }
}

#[cfg(not(target_os = "linux"))]
fn collapse_huge(_ptr: *mut u8, _bytes: usize) {}

#[cfg(not(target_os = "linux"))]
fn advise_huge(_ptr: *mut u8, _bytes: usize) {}

#[cfg(not(windows))]
fn large_alloc(_bytes: usize) -> Option<*mut u8> {
    None
}

#[cfg(not(windows))]
fn large_free(_ptr: *mut u8) {
    unreachable!("large pages are only allocated on Windows")
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    pub type Handle = *mut c_void;
    #[repr(C)]
    pub struct Luid {
        pub low: u32,
        pub high: i32,
    }
    #[repr(C)]
    pub struct TokenPrivileges {
        pub count: u32,
        pub luid: Luid,
        pub attributes: u32,
    }
    pub const TOKEN_ADJUST_PRIVILEGES: u32 = 0x20;
    pub const TOKEN_QUERY: u32 = 0x8;
    pub const SE_PRIVILEGE_ENABLED: u32 = 0x2;
    pub const MEM_COMMIT: u32 = 0x1000;
    pub const MEM_RESERVE: u32 = 0x2000;
    pub const MEM_LARGE_PAGES: u32 = 0x2000_0000;
    pub const MEM_RELEASE: u32 = 0x8000;
    pub const PAGE_READWRITE: u32 = 0x04;
    #[link(name = "kernel32")]
    extern "system" {
        pub fn GetCurrentProcess() -> Handle;
        pub fn CloseHandle(h: Handle) -> i32;
        pub fn GetLastError() -> u32;
        pub fn GetLargePageMinimum() -> usize;
        pub fn VirtualAlloc(addr: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
        pub fn VirtualFree(addr: *mut c_void, size: usize, kind: u32) -> i32;
    }
    #[link(name = "advapi32")]
    extern "system" {
        pub fn OpenProcessToken(process: Handle, access: u32, token: *mut Handle) -> i32;
        pub fn LookupPrivilegeValueW(system: *const u16, name: *const u16, luid: *mut Luid) -> i32;
        pub fn AdjustTokenPrivileges(
            token: Handle,
            disable_all: i32,
            new: *const TokenPrivileges,
            len: u32,
            prev: *mut TokenPrivileges,
            ret_len: *mut u32,
        ) -> i32;
    }
}

/// The large-page size if the process could enable SeLockMemoryPrivilege
/// (once per process), else 0.
#[cfg(windows)]
fn large_page_size() -> usize {
    static SIZE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *SIZE.get_or_init(|| {
        // SAFETY: plain Win32 calls on locals; every handle opened is closed.
        unsafe {
            let size = win::GetLargePageMinimum();
            if size == 0 {
                return 0;
            }
            let mut token: win::Handle = std::ptr::null_mut();
            if win::OpenProcessToken(win::GetCurrentProcess(), win::TOKEN_ADJUST_PRIVILEGES | win::TOKEN_QUERY, &mut token) == 0 {
                return 0;
            }
            let name: Vec<u16> = "SeLockMemoryPrivilege".encode_utf16().chain(Some(0)).collect();
            let mut tp = win::TokenPrivileges { count: 1, luid: win::Luid { low: 0, high: 0 }, attributes: win::SE_PRIVILEGE_ENABLED };
            let mut ok = win::LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut tp.luid) != 0;
            if ok {
                // Succeeds even when the right is not held; then the last
                // error is ERROR_NOT_ALL_ASSIGNED (1300).
                ok = win::AdjustTokenPrivileges(token, 0, &tp, 0, std::ptr::null_mut(), std::ptr::null_mut()) != 0
                    && win::GetLastError() == 0;
            }
            win::CloseHandle(token);
            if ok { size } else { 0 }
        }
    })
}

#[cfg(windows)]
fn large_alloc(bytes: usize) -> Option<*mut u8> {
    let page = large_page_size();
    if page == 0 {
        STATE.store(2, Ordering::Relaxed);
        return None;
    }
    let size = bytes.div_ceil(page) * page;
    // SAFETY: a fresh reservation; null on failure.
    let p = unsafe {
        win::VirtualAlloc(
            std::ptr::null_mut(),
            size,
            win::MEM_RESERVE | win::MEM_COMMIT | win::MEM_LARGE_PAGES,
            win::PAGE_READWRITE,
        )
    };
    if p.is_null() {
        STATE.store(3, Ordering::Relaxed);
        return None;
    }
    STATE.store(1, Ordering::Relaxed);
    Some(p as *mut u8)
}

#[cfg(windows)]
fn large_free(ptr: *mut u8) {
    // SAFETY: `ptr` came from VirtualAlloc in `large_alloc`.
    unsafe {
        win::VirtualFree(ptr as *mut std::ffi::c_void, 0, win::MEM_RELEASE);
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    /// Collapsing pages first written as 4 KB ones keeps their contents,
    /// whether or not the kernel supports it or finds free 2 MB pages.
    #[test]
    fn collapse_keeps_contents() {
        const MADV_NOHUGEPAGE: i32 = 15;
        let layout = Layout::from_size_align(3 * HUGE + 4096, HUGE).unwrap();
        // SAFETY: nonzero size; every access stays inside the allocation.
        unsafe {
            let p = alloc(layout);
            assert!(!p.is_null());
            madvise(p as *mut std::ffi::c_void, 3 * HUGE, MADV_NOHUGEPAGE);
            let words = std::slice::from_raw_parts_mut(p as *mut u64, layout.size() / 8);
            words.iter_mut().enumerate().for_each(|(i, w)| *w = (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            advise_huge(p, layout.size());
            collapse_huge(p, layout.size());
            assert!(words.iter().enumerate().all(|(i, &w)| w == (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)));
            dealloc(p, layout);
        }
    }
}
