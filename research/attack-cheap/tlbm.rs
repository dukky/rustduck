// Latency of a random chase over N lines: dense, or one in each 4 KB page (random line of the page), in 64 MB asked for as huge pages.
extern "C" { fn madvise(a: *mut u8, n: usize, k: i32) -> i32; fn aligned_alloc(a: usize, n: usize) -> *mut u8; }
fn main() { unsafe { let sz = 64 << 20; for huge in [true, false] { let p = aligned_alloc(2 << 20, sz); madvise(p, sz, if huge { 14 } else { 15 }); std::ptr::write_bytes(p, 0, sz);
  let mut x = 88172645463325252u64; let mut r = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
  for n in [512usize, 1024, 2048, 4096, 8192, 16384] { print!("huge {huge} lines {n:6}");
   for stride in [64usize, 4096] { let mut best = f64::MAX; for _ in 0..7 { let mut o: Vec<usize> = (0..n).map(|i| i * stride + if stride > 64 { (r() % 64) as usize * 64 } else { 0 }).collect(); for i in (1..n).rev() { let j = r() as usize % (i + 1); o.swap(i, j) }
     for i in 0..n { *(p.add(o[i]) as *mut usize) = o[(i + 1) % n] } let mut c = o[0]; for _ in 0..3 * n { c = *(p.add(c) as *const usize) }
     let t = std::time::Instant::now(); for _ in 0..2_000_000 { c = *(p.add(c) as *const usize) } let d = t.elapsed().as_nanos() as f64 / 2e6; std::hint::black_box(c); best = best.min(d) } print!("   stride {stride}: {best:5.1} ns") } println!() } } } }
