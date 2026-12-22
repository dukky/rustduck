//! One read-only copy of a big table for all engine processes of a user
//! (Linux). Matches run several engines at once; each used to read its own
//! copy of the feature weights, so the copies competed for the last-level
//! cache. Contents never change: `share` hands back bytes equal to its input.
//!
//! The copy lives in an anonymous memory file (`memfd_create`), so nothing is
//! left behind: the kernel frees it with the last process that maps it, also
//! after a crash or `kill -9`. Every user keeps the file open, and a new
//! process finds it by name under `/proc/<pid>/fd`. It is accepted only if it
//! is sealed (no process can write or resize it any more) and equal, byte for
//! byte, to the table the new process built itself.
//!
//! The mapping must be on 2 MB pages (`MADV_COLLAPSE`, Linux 6.1+; it does
//! not depend on the `shmem_enabled` setting): 4 KB pages would cost more
//! than sharing gains. Any failure, or `RUSTDUCK_NO_SHARE=1`, means "keep the
//! private copy". Other systems always do.

#[cfg(target_os = "linux")]
pub(crate) use linux::{share, Mapping};

#[cfg(not(target_os = "linux"))]
pub(crate) enum Mapping {}

#[cfg(not(target_os = "linux"))]
impl Mapping {
    pub(crate) fn as_ptr(&self) -> *const u8 {
        match *self {}
    }

    pub(crate) fn finish(&mut self) -> bool {
        match *self {}
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn share(_bytes: &[u8]) -> Option<Mapping> {
    None
}

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::{c_char, c_void};
    use std::fs::{self, File, OpenOptions};
    use std::io::Write;
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixListener};
    use std::time::Duration;

    const HUGE: usize = 2 << 20;
    const PROT_NONE: i32 = 0;
    const PROT_READ: i32 = 1;
    const MAP_SHARED: i32 = 0x01;
    const MAP_PRIVATE: i32 = 0x02;
    const MAP_FIXED: i32 = 0x10;
    const MAP_ANONYMOUS: i32 = 0x20;
    const MADV_COLLAPSE: i32 = 25;
    const MFD_CLOEXEC: u32 = 1;
    const MFD_ALLOW_SEALING: u32 = 2;
    const F_ADD_SEALS: i32 = 1033;
    const F_GET_SEALS: i32 = 1034;
    /// F_SEAL_SEAL | SHRINK | GROW | WRITE
    const SEALS: i32 = 0xF;

    extern "C" {
        fn memfd_create(name: *const c_char, flags: u32) -> i32;
        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
        fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, off: isize) -> *mut c_void;
        fn munmap(addr: *mut c_void, len: usize) -> i32;
        fn madvise(addr: *mut c_void, len: usize, advice: i32) -> i32;
    }

    /// Put the whole mapping on 2 MB pages. A free one can be missing for a
    /// moment on a busy machine; parts already done stay done.
    fn collapse(ptr: *mut c_void, len: usize) -> bool {
        for i in 0..6 {
            // Fault each part in first: the call fails (EINVAL) on an address
            // range that has no page table yet.
            for at in (0..len).step_by(HUGE) {
                // SAFETY: inside the live, readable mapping.
                unsafe { std::ptr::read_volatile((ptr as *const u8).add(at)) };
            }
            // SAFETY: a live mapping of `len` bytes; only its paging changes.
            if unsafe { madvise(ptr, len, MADV_COLLAPSE) } == 0 {
                return true;
            }
            std::thread::sleep(Duration::from_millis(1 << i));
        }
        false
    }

    /// A read-only mapping of the shared file, on 2 MB pages.
    pub(crate) struct Mapping {
        /// The whole reservation (`len + HUGE` bytes) and the aligned start in it.
        base: *mut c_void,
        ptr: *const u8,
        len: usize,
        /// Kept open: this is how later processes find the copy.
        _file: File,
        /// Held while a new copy is not on 2 MB pages yet (`finish`).
        lock: Option<UnixListener>,
    }

    // SAFETY: the mapping is read-only and sealed; nobody can write to it.
    unsafe impl Send for Mapping {}
    // SAFETY: as above.
    unsafe impl Sync for Mapping {}

    impl Mapping {
        pub(crate) fn as_ptr(&self) -> *const u8 {
            self.ptr
        }

        /// The last step, after the caller freed its own copy (a new file
        /// needs as many 2 MB pages as that held, and they can be scarce):
        /// `false` if the mapping is not on 2 MB pages. It is readable anyway.
        pub(crate) fn finish(&mut self) -> bool {
            let ok = self.lock.is_none() || collapse(self.ptr as *mut c_void, self.len);
            self.lock = None;
            ok
        }

        /// Map `len` bytes (a multiple of 2 MB) of `file`.
        fn new(file: File, len: usize) -> Option<Self> {
            // SAFETY: a fresh reservation, then a fixed mapping inside it.
            unsafe {
                let base = mmap(std::ptr::null_mut(), len + HUGE, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
                if base as isize == -1 {
                    return None;
                }
                let ptr = (base as usize).next_multiple_of(HUGE) as *mut c_void;
                let m = Self { base, ptr: ptr as *const u8, len, _file: file, lock: None };
                if mmap(ptr, len, PROT_READ, MAP_SHARED | MAP_FIXED, m._file.as_raw_fd(), 0) != ptr {
                    return None;
                }
                Some(m)
            }
        }

        fn holds(&self, bytes: &[u8]) -> bool {
            // SAFETY: `len` readable bytes that no one can change (sealed).
            unsafe { std::slice::from_raw_parts(self.ptr, self.len) == bytes }
        }
    }

    impl Drop for Mapping {
        fn drop(&mut self) {
            // SAFETY: the reservation made in `new`.
            unsafe {
                munmap(self.base, self.len + HUGE);
            }
        }
    }

    fn sealed(file: &File) -> bool {
        // SAFETY: a plain query on an open descriptor.
        unsafe { fcntl(file.as_raw_fd(), F_GET_SEALS) == SEALS }
    }

    /// A copy of `bytes` that some process of this user already published.
    fn find(name: &str, bytes: &[u8]) -> Option<Mapping> {
        let link = format!("/memfd:{name} (deleted)");
        for p in fs::read_dir("/proc").ok()?.flatten() {
            if !p.file_name().as_encoded_bytes()[0].is_ascii_digit() {
                continue;
            }
            // Other users' processes are not readable: skipped.
            let Ok(fds) = fs::read_dir(p.path().join("fd")) else { continue };
            for fd in fds.flatten() {
                if fs::read_link(fd.path()).is_ok_and(|l| l.as_os_str() == link.as_str()) {
                    let m = File::open(fd.path())
                        .ok()
                        .filter(|f| sealed(f) && f.metadata().is_ok_and(|m| m.len() == bytes.len() as u64))
                        .and_then(|f| Mapping::new(f, bytes.len()))
                        .filter(|m| m.holds(bytes) && collapse(m.ptr as *mut c_void, m.len));
                    if m.is_some() {
                        return m;
                    }
                }
            }
        }
        None
    }

    fn publish(name: &str, bytes: &[u8]) -> Option<Mapping> {
        let cname = std::ffi::CString::new(name).ok()?;
        // SAFETY: a valid C string; the new descriptor is owned by `file`.
        let mut file = unsafe {
            let fd = memfd_create(cname.as_ptr(), MFD_CLOEXEC | MFD_ALLOW_SEALING);
            if fd < 0 {
                return None;
            }
            File::from_raw_fd(fd)
        };
        file.write_all(bytes).ok()?;
        // SAFETY: a plain call on an open descriptor.
        if unsafe { fcntl(file.as_raw_fd(), F_ADD_SEALS, SEALS) } != 0 {
            return None;
        }
        // Kernels before 6.7 map a sealed file only through a read-only descriptor.
        let ro = OpenOptions::new().read(true).open(format!("/proc/self/fd/{}", file.as_raw_fd())).ok()?;
        Mapping::new(ro, bytes.len())
    }

    /// A shared copy of `bytes`, found or published; `None`: keep your own.
    /// Free your own, then call `finish` on it.
    pub(crate) fn share(bytes: &[u8]) -> Option<Mapping> {
        if bytes.is_empty() || bytes.len() % HUGE != 0 || std::env::var_os("RUSTDUCK_NO_SHARE").is_some() {
            return None;
        }
        // Only a name: `find` compares the contents.
        let hash = bytes.chunks_exact(8).fold(0xcbf2_9ce4_8422_2325u64, |h, c| {
            (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x0000_0100_0000_01b3).rotate_left(29)
        });
        let name = format!("rustduck-ft-{hash:016x}");
        // Two engines started together must not both publish: the holder of
        // this socket name does. The kernel drops it if the holder dies.
        let addr = SocketAddr::from_abstract_name(&name).ok()?;
        for _ in 0..200 {
            if let Some(m) = find(&name, bytes) {
                return Some(m);
            }
            if let Ok(lock) = UnixListener::bind_addr(&addr) {
                return find(&name, bytes).or_else(|| {
                    let mut m = publish(&name, bytes)?;
                    m.lock = Some(lock);
                    Some(m)
                });
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn shared_copy_is_found_checked_and_released() {
            let mut a: Vec<u8> = (0..HUGE as u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect();
            let Some(mut first) = share(&a) else { return };
            if !first.finish() {
                eprintln!("no 2 MB shared pages here: private copies stay in use");
                return;
            }
            let second = share(&a).expect("second user");
            assert!(first.holds(&a) && second.holds(&a));
            assert_eq!(first._file.metadata().unwrap().len(), HUGE as u64);
            use std::os::unix::fs::MetadataExt;
            assert_eq!(first._file.metadata().unwrap().ino(), second._file.metadata().unwrap().ino());
            // Sealed: neither writable nor reopenable for writing.
            let path = format!("/proc/self/fd/{}", first._file.as_raw_fd());
            if let Ok(mut w) = OpenOptions::new().write(true).open(path) {
                assert!(w.write_all(b"x").is_err());
            }
            // A file of the right name with other contents is refused.
            let name = "rustduck-ft-test-collision";
            let bad = publish(name, &a).unwrap();
            a[5] ^= 1;
            assert!(find(name, &a).is_none());
            drop(bad);
            a[5] ^= 1;
            assert!(find(name, &a).is_none());
        }
    }
}
