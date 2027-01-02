// Validate the stable probe's tags on the trace, including the empty-slot sentinel.
include!("reuse.rs");
fn main() {
    let traces = read();
    let mut count = [0usize; 3];
    let mut calls = 0;
    let mut slots = vec![(0u64, None); 3 * 2048];
    for pass in 0..8 {
        for j in 0..6 {
            for (i, rows) in traces.iter().enumerate() {
                let epoch = hash((pass * 10000 + j * 100 + i + 1) as u64);
                for b in rows {
                    let p = hash(b[0]) ^ hash(b[6]).rotate_left(13);
                    let m = hash(b[1]).rotate_left(1)
                        ^ hash(b[7]).rotate_left(17)
                        ^ hash(b[2]).rotate_left(31)
                        ^ hash(b[8]).rotate_left(47);
                    let mut bits = [b[0], b[6], b[1], b[7], b[2], b[8]];
                    for (g, k) in [p ^ m, m, p].into_iter().enumerate() {
                        if g == 1 {
                            bits[..2].fill(0);
                        }
                        if g == 2 {
                            bits = [b[0], b[6], 0, 0, 0, 0];
                        }
                        let tag = k ^ epoch;
                        let slot = &mut slots[g * 2048 + (tag as usize & 2047)];
                        if slot.0 == tag {
                            assert_eq!(slot.1, Some((epoch, bits)));
                        } else {
                            count[g] += 1;
                            *slot = (tag, Some((epoch, bits)));
                        }
                    }
                    calls += 1;
                }
            }
        }
    }
    println!(
        "joint, minors, pawns miss % {:?} over {} probes",
        count.map(|n| 100. * n as f64 / calls as f64),
        calls
    );
}
