//! Diagnostic only (never merged): memory wait per data structure. A site
//! touches the lines a step is about to use twice between fences; the first
//! pass less the second is the wait beyond L1, with every load overlapped.
//! `RUSTDUCK_MD` is a bit mask of sites; the UCI command `memdiag` prints.
pub static mut MASK: u32 = 0;
pub static mut ACC: [[u64; 5]; 16] = [[0; 5]; 16];
pub const NAMES: [&str; 16] = ["tt-probe", "evalcache", "corr", "tt-store", "quiet-hist", "quiet-cont", "ft-rows", "acc-src", "acc-dst", "l1-weights", "finny-entry", "refresh-rows", "capt-hist", "slot+picker", "control", "-"];
pub fn init() {
    let m = std::env::var("RUSTDUCK_MD").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    unsafe { MASK = m }
}
#[inline(always)]
pub fn on(s: usize) -> bool {
    unsafe { std::ptr::read_volatile(&raw const MASK) >> s & 1 != 0 }
}
pub struct L { p: [*const u8; 400], n: usize }
impl L {
    pub fn new() -> Self { L { p: [std::ptr::null(); 400], n: 0 } }
    #[inline(always)]
    pub fn add<T>(&mut self, p: *const T) { if self.n < 400 { self.p[self.n] = p as *const u8; self.n += 1; } }
    pub fn span<T>(&mut self, p: *const T, bytes: usize) { for i in (0..bytes).step_by(64) { self.add((p as *const u8).wrapping_add(i)); } }
}
#[inline(never)]
pub fn touch(s: usize, l: &L) {
    use std::arch::x86_64::*;
    if l.n == 0 { return; }
    #[inline(always)]
    fn pass(l: &L) { for p in &l.p[..l.n] { unsafe { std::ptr::read_volatile(*p) }; } }
    // SAFETY: diagnostic; the pointers come from live structures.
    unsafe {
        _mm_lfence(); let t0 = _rdtsc(); _mm_lfence();
        pass(l);
        _mm_lfence(); let t1 = _rdtsc(); _mm_lfence();
        pass(l);
        _mm_lfence(); let t2 = _rdtsc(); _mm_lfence();
        let a = &mut *(&raw mut ACC[s]);
        a[0] += 1; a[1] += l.n as u64; a[2] += t1 - t0; a[3] += t2 - t1;
        a[4] += (t1 - t0 > t2 - t1 + 200) as u64;
    }
}
pub fn report() {
    let a = unsafe { &*(&raw const ACC) };
    for (s, a) in a.iter().enumerate().filter(|(_, a)| a[0] > 0) {
        println!("md {} calls {} lines {} first {} second {} slow {}", NAMES[s], a[0], a[1], a[2], a[3], a[4]);
    }
}
