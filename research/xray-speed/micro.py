# micro.py DIR: adds to DIR/src a benchmark of xray::diff alone: XREC=1 v/NAME < bench
import sys
p=sys.argv[1]+'/src/rel.rs'; s=open(p).read()
a="            xray::diff(rows, x, old, new, now, at, flip, l);"
if a not in s:
    a="            xray::diff(rows, x, old, new, old.sliders | xray::sliders(b), at, flip, l);"; call="xray::diff(rows, x, &r.0, &r.1, r.0.sliders | r.1.sliders, r.2, r.3, l)"
else: call="xray::diff(rows, x, &r.0, &r.1, r.1.sliders, r.2, r.3, l)"
if a not in s:
    a="            xray::diff(rows, x, old, new, at, flip, l);"; call="xray::diff(rows, x, &r.0, &mut r.1.clone(), r.2, r.3, l)"
assert s.count(a)==1
s=s.replace(a,a+'''
            #[cfg(target_arch = "x86_64")]
            {
                static mut REC: Vec<(Seen, Seen, u64, [usize; 2], usize, usize)> = Vec::new();
                static mut K: usize = 0;
                #[allow(static_mut_refs)]
                unsafe {
                    K += 1;
                    if K % 89 == 0 { REC.push((*old, *new, at, flip, l.gone, l.n)); }
                    if REC.len() == 1024 {
                        let mut best = [u64::MAX; 2]; let mut perm: Vec<usize> = (0..1024).collect(); let mut z = 88172645463325252u64;
                        for _ in 0..3000 {
                            for k in (1..1024).rev() { z ^= z << 13; z ^= z >> 7; z ^= z << 17; perm.swap(k, z as usize % (k + 1)); }
                            for v in 0..2 {
                                let t = std::arch::x86_64::_rdtsc();
                                for i in 0..1024 {
                                    let p = REC.as_ptr().wrapping_add(perm[i + 3 & 1023]) as *const u8;
                                    for o in [0, 512, 576, 640, 640 + 512, 640 + 576] { crate::tt::prefetch_line(&*p.wrapping_add(o)); }
                                    let r = REC.get_unchecked_mut(perm[i]);
                                    (l.gone, l.n) = (0, r.5.min(40));
                                    if v == 1 { CALL; }
                                    std::hint::black_box(&*l);
                                }
                                best[v] = best[v].min(std::arch::x86_64::_rdtsc() - t);
                            }
                        }
                        eprintln!("MICRO {:.1} ticks a call", (best[1] - best[0]) as f64 / 1024.0);
                        std::process::exit(0);
                    }
                }
            }'''.replace('CALL',call),1)
open(p,'w').write(s)
