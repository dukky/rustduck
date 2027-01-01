//! mask NET.rel COUNTS OUT.rel NAME...: changes the through-blocker rows of a trained net; prints the share of the traffic (changed rows) left.
const REL: usize = 75040; const N: usize = 55296; const W: usize = 512;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut b = std::fs::read(&a[1]).unwrap(); let c: Vec<f64> = std::fs::read(&a[2]).unwrap().chunks_exact(4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as f64).collect();
    let v = [1, 3, 3, 5, 9, 99]; let tot: f64 = c.iter().sum(); let mut left = tot; let mut alive = vec![true; N];
    let dec = |i: usize| { let (sq, r) = (i % 64, i / 64); let (t, r) = (r % 12, r / 12); let (x, s) = (r % 12, r / 12); (s / 3, s % 3 + 2, x / 6, x % 6, t / 6, t % 6, sq) };
    for name in &a[4..] {
        if let Some(m) = name.strip_prefix("merge-") {
            // weighted mean over what is left out of the key
            let key = |i: usize| { let (sc, sk, xc, xk, tc, tk, q) = dec(i); match m { "slider" => (sc, 0, xc, xk, tc, tk, q), "blocker" => (sc, sk, xc, 0, tc, tk, q), "target" => (sc, sk, xc, xk, tc, 0, q), "square" => (sc, sk, xc, xk, tc, tk, 0), "file" => (sc, sk, xc, xk, tc, tk, q / 8), "rank" => (sc, sk, xc, xk, tc, tk, q % 8),
                "minors" => { let k = |k: usize| if k == 2 { 1 } else { k }; (sc, sk, xc, k(xk), tc, k(tk), q) }, _ => panic!() } };
            let mut g = std::collections::HashMap::<_, (f64, Vec<f64>)>::new();
            for i in 0..N { let e = g.entry(key(i)).or_insert((0., vec![0.; W])); let w = c[i] + 0.01; e.0 += w; for j in 0..W { let o = 2 * ((REL + i) * W + j); e.1[j] += w * i16::from_le_bytes([b[o], b[o + 1]]) as f64; } }
            for i in 0..N { let e = &g[&key(i)]; for j in 0..W { let o = 2 * ((REL + i) * W + j); b[o..o + 2].copy_from_slice(&((e.1[j] / e.0).round() as i16).to_le_bytes()); } }
            continue;
        }
        if let Some(k) = name.strip_prefix("cols-") { let k: usize = k.parse().unwrap(); for i in 0..N { for j in 0..W { if j % 256 >= k { let o = 2 * ((REL + i) * W + j); b[o] = 0; b[o + 1] = 0; } } } continue; }
        for i in 0..N {
            let (sc, sk, xc, xk, tc, tk, _) = dec(i); let (own_x, own_t) = (sc == xc, sc == tc);
            let battery = own_x && own_t && (2..=4).contains(&xk);
            let hit = match name.as_str() { "none" => false, "all" => true, "own-own" => own_x && own_t, "own-enemy" => own_x && !own_t, "enemy-own" => !own_x && own_t, "enemy-enemy" => !own_x && !own_t,
                "ee-king" => !own_x && !own_t && tk == 5, "ee-more" => !own_x && !own_t && tk != 5 && v[tk] > v[xk], "ee-rest" => !own_x && !own_t && tk != 5 && v[tk] <= v[xk],
                "oo-battery" => battery, "oo-rest" => own_x && own_t && !battery, "oo-rest-pawn-blocks" => own_x && own_t && xk == 0, "oo-rest-piece-blocks" => own_x && own_t && !battery && xk != 0,
                "oe-pawn-target" => own_x && !own_t && tk == 0, "oe-rest" => own_x && !own_t && tk != 0, "oe-pawn-blocks" => own_x && !own_t && xk == 0, "oe-piece-blocks" => own_x && !own_t && xk != 0,
                "slider-b" => sk == 2, "slider-r" => sk == 3, "slider-q" => sk == 4, "target-k" => tk == 5, "target-p" => tk == 0, "blocker-k" => xk == 5, "blocker-p" => xk == 0, "cheap-target" => tk <= 2, "blocker-pinned" => !own_x && !own_t && tk >= 4, _ => panic!("{name}") };
            if hit && alive[i] { alive[i] = false; left -= c[i]; for o in 2 * (REL + i) * W..2 * (REL + i + 1) * W { b[o] = 0 } }
        }
    }
    std::fs::write(&a[3], b).unwrap(); print!("{:.3}", left / tot);
}
