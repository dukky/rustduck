//! Diagnostic: mispredicted branches per region, read with rdpmc between fences.
use std::arch::asm;
extern "C" { fn syscall(n: i64, ...) -> i64; fn mmap(a: *mut u8, l: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut u8; }
static mut IDX: u32 = 0; static mut LAST: u64 = 0; static mut PREV: u32 = 0;
static mut T: [(u32, u32, u64, u64); 1 << 14] = [(0, 0, 0, 0); 1 << 14];
static mut ON: bool = false;
pub struct G; impl Drop for G { fn drop(&mut self) { dump() } }
#[inline(always)] unsafe fn rd() -> u64 { let (a, d): (u32, u32); asm!("lfence", "rdpmc", "lfence", in("ecx") IDX, out("eax") a, out("edx") d, options(nostack, nomem)); (d as u64) << 32 | a as u64 }
pub fn init() { unsafe {
    if ON { return; } ON = true;
    let mut at = [0u64; 14]; at[0] = 4 | 112 << 32; at[1] = std::env::var("PMEV").ok().and_then(|x| u64::from_str_radix(&x, 16).ok()).unwrap_or(0xc3); at[5] = 1 << 5 | 1 << 6;
    let fd = syscall(298, at.as_ptr(), 0i64, -1i64, -1i64, 0i64); assert!(fd >= 0);
    let p = mmap(std::ptr::null_mut(), 4096, 1, 1, fd as i32, 0);
    let i = std::ptr::read_volatile(p.add(12) as *const u32); let cap = std::ptr::read_volatile(p.add(40) as *const u64);
    eprintln!("pm index {i} cap {cap:x}"); assert!(i > 0); IDX = i - 1;
    LAST = rd();
} }
#[inline(never)] pub fn mark(id: u32) { unsafe { if !ON { return; }
    let n = rd(); let k = PREV.wrapping_mul(0x9E3779B1) ^ id.wrapping_mul(0x85EBCA6B); let mut h = (k >> 18) as usize;
    let t = &mut *std::ptr::addr_of_mut!(T);
    while t[h].2 != 0 && (t[h].0, t[h].1) != (PREV, id) { h = (h + 1) & ((1 << 14) - 1); }
    t[h].0 = PREV; t[h].1 = id; t[h].2 += 1; t[h].3 += n.wrapping_sub(LAST) & 0xffff_ffff_ffff;
    PREV = id; LAST = rd();
} }
pub fn dump() { unsafe { let t = &*std::ptr::addr_of!(T); let mut s = String::new(); for e in t.iter().filter(|e| e.2 > 0) { s += &format!("{} {} {} {}\n", e.0, e.1, e.2, e.3); } let _ = std::fs::write(std::env::var("PMOUT").unwrap_or("pm.out".into()), s); } }
