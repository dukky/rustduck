// Each projection gets its own direct-mapped cache. Matches compare all selected group hashes and the two orientation bits.
type Board = [u64; 12];
#[derive(Clone, Copy, Default)]
struct Key {
    part: [u64; 3],
    mirror: u64,
}
fn hash(x: u64) -> u64 {
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
fn key(b: &Board, kind: bool) -> Key {
    let mut k = Key::default();
    for i in 0..12 {
        let ix = if i % 6 == 0 {
            0
        } else if kind {
            1 + (i % 6 > 2) as usize
        } else {
            1 + i / 6
        };
        k.part[ix] ^= hash(b[i].wrapping_add((i as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15)));
    }
    let right = 0xf0f0f0f0f0f0f0f0;
    k.mirror = hash((b[5] & right != 0) as u64 + 2 * (b[11] & right != 0) as u64);
    k
}
fn read() -> Vec<Vec<Board>> {
    let bytes = std::fs::read("tmp/parts/main/boards.bin").unwrap();
    let mut v = bytes.as_slice();
    let mut traces = vec![];
    while !v.is_empty() {
        let len = u32::from_le_bytes(v[..4].try_into().unwrap()) as usize;
        v = &v[4..];
        let b: Vec<Board> = v[96..96 * len]
            .chunks_exact(96)
            .map(|r| {
                std::array::from_fn(|i| u64::from_le_bytes(r[8 * i..8 * i + 8].try_into().unwrap()))
            })
            .collect();
        traces.push(b);
        v = &v[96 * len..];
    }
    assert_eq!(traces.len(), 64);
    traces
}
fn rates(traces: &[Vec<Board>]) {
    let n = traces.iter().map(Vec::len).sum::<usize>();
    println!("misses {n}");
    for kind in [false, true] {
        let keys: Vec<Vec<_>> = traces
            .iter()
            .map(|t| t.iter().map(|b| key(b, kind)).collect())
            .collect();
        for cap in [256usize, 2048, 16384] {
            let mut rates = [0.; 7];
            for (j, mask) in [1, 2, 4, 3, 5, 6, 7].into_iter().enumerate() {
                let mut slots = vec![None; cap];
                let mut misses = 0;
                for t in &keys {
                    slots.fill(None);
                    for k in t {
                        let tags: [u64; 4] = std::array::from_fn(|i| {
                            if i == 3 {
                                k.mirror
                            } else if mask & (1 << i) != 0 {
                                k.part[i]
                            } else {
                                0
                            }
                        });
                        let ix = (tags.iter().fold(0, |x, y| x ^ y) as usize) & (cap - 1);
                        if slots[ix] != Some(tags) {
                            slots[ix] = Some(tags);
                            misses += 1;
                        }
                    }
                }
                rates[j] = misses as f64 / n as f64;
            }
            println!(
                "kind {kind} cap {cap} miss % {:?}, singleton sum {:.3}, pair sum {:.3}",
                rates.map(|x| (x * 1000.).round() / 10.),
                rates[..3].iter().sum::<f64>(),
                rates[3..6].iter().sum::<f64>()
            );
        }
    }
}
