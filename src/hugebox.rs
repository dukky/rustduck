//! `HugeBox`: one large structure on 2 MB pages (see `hugemem`).

use crate::hugemem::HugeBuf;

const PAGE: usize = 2 << 20;

/// One `T` in whole 2 MB pages of its own (`HugeBuf`), for structures of a
/// few hundred KB and more that the search reads all over.
pub(crate) struct HugeBox<T> {
    pages: HugeBuf<Page>,
    _owns: std::marker::PhantomData<T>,
}

#[derive(Clone, Copy)]
#[repr(C, align(4096))]
struct Page([u8; PAGE]);

impl<T> HugeBox<T> {
    const PAGES: usize = {
        assert!(std::mem::align_of::<T>() <= std::mem::align_of::<Page>());
        std::mem::size_of::<T>().div_ceil(PAGE)
    };

    pub(crate) fn new(value: T) -> Self {
        // SAFETY: all-zero is a valid `Page`.
        let mut pages = unsafe { HugeBuf::<Page>::zeroed(Self::PAGES) };
        // SAFETY: the pages are large and aligned enough for a `T` (`PAGES`).
        unsafe { (pages.as_mut_ptr() as *mut T).write(value) };
        Self { pages, _owns: std::marker::PhantomData }
    }

    /// An all-zero `T`, never built on the stack.
    ///
    /// # Safety
    /// The all-zero bit pattern must be a valid `T`.
    pub(crate) unsafe fn zeroed() -> Self {
        const { assert!(Self::PAGES > 0) };
        // SAFETY: all-zero is a valid `Page` and, per the caller, a valid `T`.
        Self { pages: unsafe { HugeBuf::zeroed(Self::PAGES) }, _owns: std::marker::PhantomData }
    }
}

impl<T: Copy> Clone for HugeBox<T> {
    fn clone(&self) -> Self {
        // SAFETY: the zeroed pages are overwritten with a valid `T` at once.
        unsafe {
            let mut b = Self { pages: HugeBuf::zeroed(Self::PAGES), _owns: std::marker::PhantomData };
            std::ptr::copy_nonoverlapping(&**self, b.pages.as_mut_ptr() as *mut T, 1);
            b
        }
    }
}

impl<T> Drop for HugeBox<T> {
    fn drop(&mut self) {
        // SAFETY: `pages` holds a `T`, dropped only here.
        unsafe { std::ptr::drop_in_place(self.pages.as_mut_ptr() as *mut T) };
    }
}

impl<T> std::ops::Deref for HugeBox<T> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &T {
        // SAFETY: `pages` holds a valid `T` from construction to drop.
        unsafe { &*(self.pages.as_ptr() as *const T) }
    }
}

impl<T> std::ops::DerefMut for HugeBox<T> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: as in `deref`, and `&mut self` is exclusive.
        unsafe { &mut *(self.pages.as_mut_ptr() as *mut T) }
    }
}
