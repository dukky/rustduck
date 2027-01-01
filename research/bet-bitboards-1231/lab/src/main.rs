//! lab TASK LOG [max records] [parts]: first tests of learned bit circuits; see docs/bet-bitboards-2026-12-31.md
mod board; mod gates; mod learn; mod soft;
use board::*; use gates::*; use learn::*;

const VAL: [i32; 6] = [100, 320, 330, 500, 950, 0];
fn part(root: u32) -> u8 { match mix(root as u64 ^ 0xb17) % 10 { 0..=6 => 0, 7 => 1, _ => 2 } }
fn mat(p: &Pos) -> i32 { (0..5).map(|k| VAL[k] * (p.b[0][k].count_ones() as i32 - p.b[1][k].count_ones() as i32)).sum() }
fn kind(p: &Pos, c: usize, s: u32) -> usize { (0..6).find(|&k| p.b[c][k] >> s & 1 == 1).unwrap_or(6) }
fn es(cp: i32) -> f32 { sig(cp as f64 / 180.0) as f32 }
/// Another record of nearly the same number of men (and depth).
fn partners(r: &[Rec]) -> Vec<usize> {
    let mut o: Vec<usize> = (0..r.len()).collect(); o.sort_by_key(|&i| (r[i].p.men(), r[i].x[0], mix(i as u64)));
    let mut q = vec![0; r.len()]; for j in 0..o.len() { let mut k = (j + 7) % o.len(); while r[o[k]].root == r[o[j]].root { k = (k + 1) % o.len() } q[o[j]] = o[k] } q
}

type Trip = (u32, f64, f64);
/// Share of the weight of good rows found among the `frac` of all test rows with the highest scores.
fn caught(y: &Y, s: &[f32], w: &[f32], frac: f64) -> Vec<Trip> {
    let mut i: Vec<usize> = (0..y.n()).filter(|&i| y.part[i] == 2).collect(); i.sort_by(|&a, &b| s[b].total_cmp(&s[a]).then(mix(a as u64).cmp(&mix(b as u64)))); let k = (i.len() as f64 * frac) as usize;
    i.iter().enumerate().map(|(r, &i)| (y.root[i], w[i] as f64, if r < k { w[i] as f64 } else { 0.0 })).collect()
}
fn by_root(v: &[Trip]) -> std::collections::BTreeMap<u32, (f64, f64)> { let mut m = std::collections::BTreeMap::new(); for (r, a, b) in v { let e: &mut (f64, f64) = m.entry(*r).or_default(); e.0 += a; e.1 += b } m }
fn show_caught(tag: &str, y: &Y, base: &[f32], s: &[f32], w: &[f32]) {
    print!("  {tag:9}");
    for f in [0.02, 0.05, 0.1, 0.2] {
        let (a, b) = (by_root(&caught(y, base, w, f)), by_root(&caught(y, s, w, f)));
        let v: Vec<(f64, f64)> = b.values().cloned().collect(); let d: Vec<(f64, f64)> = b.iter().map(|(k, x)| (x.0, x.1 - a[k].1)).collect(); let (x, d) = (ratio(&v), ratio(&d));
        print!(" | {:.0}%: {:.1} ({:+.1} [{:+.1}, {:+.1}])", f * 100.0, x.0, d.0, d.1, d.2)
    }
    println!();
}
/// Share of rows that can be dropped (lowest scores first) while losing `loss` of the good weight.
fn dropped(y: &Y, s: &[f32], w: &[f32], loss: f64) -> f64 {
    let mut i: Vec<usize> = (0..y.n()).filter(|&i| y.part[i] == 2).collect(); i.sort_by(|&a, &b| s[a].total_cmp(&s[b]).then(mix(a as u64).cmp(&mix(b as u64))));
    let t: f64 = i.iter().map(|&i| w[i] as f64).sum(); let mut a = 0.0; for (r, &j) in i.iter().enumerate() { a += w[j] as f64; if a > loss * t { return 100.0 * r as f64 / i.len() as f64 } } 100.0
}
/// Quiets tried before the first good one, by node.
fn tries(y: &Y, s: &[f32]) -> Vec<Trip> {
    let n = y.n(); let mut v = vec![]; let mut a = 0;
    while a < n {
        let mut b = a + 1; while b < n && y.grp[b] == y.grp[a] { b += 1 }
        if y.part[a] == 2 { let best = (a..b).filter(|&i| y.t[i] > 0.0).map(|i| s[i]).fold(f32::MIN, f32::max); let t = (a..b).filter(|&i| y.t[i] <= 0.0).map(|i| if s[i] > best { 1.0 } else if s[i] == best { 0.5 } else { 0.0 }).sum::<f64>(); v.push((y.root[a], 1.0, t)) }
        a = b
    }
    v
}

struct Task { y: Y, cheap: Cols, src: Src, shuf: Src, lits: Vec<u8>, steps: bool, w: Vec<f32>, rank: bool, today: Option<Vec<f32>>, cost: Vec<f32> }
#[derive(Clone)] struct W([u64; L]);
impl Default for W { fn default() -> Self { W([0; L]) } }
fn bit(m: u64, s: u32) -> u8 { (m >> s & 1) as u8 }
/// Rows are (record, item) pairs.
fn move_src(r: &[Rec], lit: &[W], rows: &[(usize, usize)], other: Option<&[usize]>) -> Src {
    let sq = |&(a, b): &(usize, usize)| { let m = r[a].items[b][0] as u16; ((m & 63) as u32, (m >> 6 & 63) as u32) };
    let of = |a: usize| other.map_or(a, |o| o[a]);
    Src::Moves { t: par(L, |l| rows.iter().map(|x| bit(lit[of(x.0)].0[l], sq(x).1)).collect()), f: par(L, |l| rows.iter().map(|x| bit(lit[of(x.0)].0[l], sq(x).0)).collect()),
        k: par(6, |k| rows.iter().map(|x| (kind(&r[x.0].p, 0, sq(x).0) == k) as u8).collect()) }
}
fn board_src(r: &[Rec], lit: &[W], rows: &[(usize, usize)], other: Option<&[usize]>) -> Src {
    let of = |a: usize| other.map_or(a, |o| o[a]);
    let tl: Vec<W> = par(rows.len(), |i| W(r[of(rows[i].0)].p.turned().literals()));
    let kz = NAMES.iter().position(|n| *n == "Kzone").unwrap();
    Src::Boards { m: (0..L).map(|k| [rows.iter().map(|x| lit[of(x.0)].0[k]).collect(), tl.iter().map(|t| t.0[k]).collect()]).collect(),
        reg: (0..rows.len()).map(|i| [[!0, lit[of(rows[i].0)].0[kz], !0 << 32], [!0, tl[i].0[kz], !0 << 32]]).collect() }
}
/// Place of each quiet in today's order, 0 = first.
fn order(x: &Rec) -> Vec<usize> {
    let s: Vec<i64> = x.items.iter().map(|i| { let (h, ch, k) = (i[1] as i64, i[2] as i64, i[4]); let s = h + ch - 100 + [0, 10_000, 20_000, 30_000][k as usize]; (if k > 0 || h > 0 || ch > 0 { s + 200_000 } else { s.max(h) }) + if i[7] != 0 { x.x[9] as i64 } else { 0 } }).collect();
    let mut o: Vec<usize> = (0..s.len()).collect(); o.sort_by_key(|&i| -s[i]); let mut p = vec![0; s.len()]; for (a, b) in o.into_iter().enumerate() { p[b] = a } p
}

/// Nodes with something to order: a good quiet and a bad one.
fn used(task: &str, x: &Rec) -> bool { (task != "order" && task != "blank") || x.items.iter().any(|i| i[9] == 1) && !x.items.iter().all(|i| i[9] != 0) }

fn build(task: &str, r: &[Rec]) -> Task {
    let lit: Vec<W> = par(r.len(), |i| W(r[i].p.literals())); let q = partners(r);
    let mut rows: Vec<(usize, usize)> = vec![]; let mut t = vec![]; let mut w = vec![]; let mut c = Cols::new(); let mut loss = Loss::Logit; let mut today: Option<Vec<f32>> = None;
    let ban = std::env::var("LAB_NO").unwrap_or_default(); let mut lits: Vec<u8> = (0..L as u8).filter(|&l| !ban.split(',').any(|b| b == NAMES[l as usize])).collect(); let (mut rank, mut moves) = (false, true);
    const FAR: i32 = 30_000; // a value that does not exist
    match task {
        "order" | "blank" | "late" | "none" | "first" => {
            rank = task == "order" || task == "blank"; if rank { loss = Loss::Soft }
            let mut pos = vec![];
            for (a, x) in r.iter().enumerate() {
                let o = order(x); let good = x.items.iter().filter(|i| i[9] == 1).count();
                if !used(task, x) { continue }
                for (b, i) in x.items.iter().enumerate() {
                    if i[9] == 2 { continue }
                    match task { "late" => if i[10] == 2 || o[b] < 3 { continue }, "none" => if o[b] < 2 { continue }, "first" => if i[1] != 0 || i[2] != 0 { continue }, _ => {} }
                    let v = match task { "order" | "blank" => i[9] as f32 / good as f32, "late" => i[10] as f32, _ => i[9] as f32 };
                    rows.push((a, b)); t.push(v); w.push(v); pos.push(o[b] as f32);
                }
            }
            today = (task != "blank").then(|| pos.iter().map(|p| -p).collect());
            let it = |k: usize| rows.iter().map(|x| r[x.0].items[x.1][k] as f32).collect::<Vec<f32>>(); let no = |k: usize| rows.iter().map(|x| r[x.0].x[k] as f32).collect::<Vec<f32>>();
            if task != "blank" { if task != "first" { c.num("hist", it(1)); c.num("cont", it(2)); } c.num("pawnhist", it(3)); c.num("killer", it(4)); }
            c.num("check", it(5)); c.num("see", it(6)); c.num("escape", it(7));
            c.num("mover", rows.iter().map(|x| kind(&r[x.0].p, 0, r[x.0].items[x.1][0] as u16 as u32 & 63) as f32).collect());
            c.num("men", rows.iter().map(|x| r[x.0].p.men() as f32).collect()); c.num("depth", no(0));
            let sq = |x: &(usize, usize)| r[x.0].items[x.1][0] as u16 as u32;
            c.num("fromrank", rows.iter().map(|x| (sq(x) >> 3 & 7) as f32).collect()); c.num("torank", rows.iter().map(|x| (sq(x) >> 9 & 7) as f32).collect());
            c.num("fromfile", rows.iter().map(|x| (sq(x) & 7) as f32).collect()); c.num("tofile", rows.iter().map(|x| (sq(x) >> 6 & 7) as f32).collect());
            c.num("se-alpha", rows.iter().map(|x| (r[x.0].x[2] - r[x.0].x[1]) as f32).collect());
            c.num("nmoves", rows.iter().map(|x| r[x.0].items.len() as f32).collect());
            if !rank {
                c.num("order", pos); if task != "first" { c.num("child-alpha", it(8)); }
                for (n, k) in [("cut", 3), ("improving", 4), ("idx", 5), ("tt", 7), ("pv", 10)] { c.num(n, no(k)) }
                c.num("better2", rows.iter().map(|x| { let v = &r[x.0].x; if v[8].abs() > FAR { 0.0 } else { (v[2] - v[8]) as f32 } }).collect());
            }
        }
        "policy" => {
            loss = Loss::Soft; rank = true;
            for (a, x) in r.iter().enumerate() { if !x.items.iter().any(|i| i[9] == 1) { continue } for (b, i) in x.items.iter().enumerate() { rows.push((a, b)); t.push(i[9] as f32); w.push(i[9] as f32) } }
            let it = |k: usize| rows.iter().map(|x| r[x.0].items[x.1][k] as f32).collect::<Vec<f32>>(); let sq = |x: &(usize, usize)| r[x.0].items[x.1][0] as u16 as u32;
            c.num("check", it(5)); c.num("see", it(6)); c.num("tactical", it(7)); c.num("promo", rows.iter().map(|x| (sq(x) >> 12 & 7) as f32).collect());
            c.num("mover", rows.iter().map(|x| kind(&r[x.0].p, 0, sq(x) & 63) as f32).collect()); c.num("victim", rows.iter().map(|x| kind(&r[x.0].p, 1, sq(x) >> 6 & 63) as f32).collect());
            c.bits("from", rows.iter().map(|x| (sq(x) & 63) as u8).collect()); c.bits("to", rows.iter().map(|x| (sq(x) >> 6 & 63) as u8).collect()); c.num("men", rows.iter().map(|x| r[x.0].p.men() as f32).collect());
        }
        "qcap" => {
            for (a, x) in r.iter().enumerate() { for (b, i) in x.items.iter().enumerate() { rows.push((a, b)); t.push(i[5] as f32); w.push(i[5] as f32) } }
            let it = |k: usize| rows.iter().map(|x| r[x.0].items[x.1][k] as f32).collect::<Vec<f32>>(); let sq = |x: &(usize, usize)| r[x.0].items[x.1][0] as u16 as u32;
            let gap = |x: &(usize, usize)| r[x.0].x[3] as f32 - r[x.0].items[x.1][3] as f32;
            c.num("caphist", it(1)); c.num("see", it(2)); c.num("se-alpha", rows.iter().map(gap).collect()); c.num("se+see-alpha", rows.iter().map(|x| gap(x) + r[x.0].items[x.1][2] as f32).collect());
            c.num("mover", rows.iter().map(|x| kind(&r[x.0].p, 0, sq(x) & 63) as f32).collect()); c.num("victim", rows.iter().map(|x| kind(&r[x.0].p, 1, sq(x) >> 6 & 63) as f32).collect());
            c.num("men", rows.iter().map(|x| r[x.0].p.men() as f32).collect()); c.num("which", rows.iter().map(|x| x.1 as f32).collect());
            c.num("recapture", rows.iter().map(|x| r[x.0].p.last.is_some_and(|l| l.1 == sq(x) >> 6 & 63) as u8 as f32).collect());
        }
        _ => {
            moves = false;
            for (a, x) in r.iter().enumerate() {
                let v = &x.x; let yes = |g: bool| (g as u8 as f32, g as u8 as f32);
                let (y, ww) = match task {
                    // V: depth alpha beta thr se ce raw up1 up2 improving quiescence truth noisy ttdepth ply
                    "cutsafe" => { if v[4] < v[3] { continue } let bad = v[11] < v[2]; (bad as u8 as f32, if bad { es(v[2]) - es(v[11]) } else { 0.0 }) }
                    "blow" => { if v[0] != 0 || v[4] >= v[2] || v[12] != 0 { continue } let g = v[11] >= v[2]; (g as u8 as f32, if g { es(v[11]) - es(v[2]) } else { 0.0 }) }
                    "quiet" => { if v[0] != 0 || v[4] >= v[2] { continue } yes(v[10] > v[4] + 5 && v[10] > v[1]) }
                    "resid" | "pawns" | "error" => { if v[12] != 0 && task != "error" { continue } loss = Loss::Sq; (10.0 * (es(v[11]) - es(v[if task == "error" { 4 } else { 5 }])), 0.0) }
                    "filter" => { if v[13] >= 0 || v[7].abs() > FAR && v[8].abs() > FAR { continue } yes(v[6] >= v[3]) }
                    "eval" => { loss = Loss::Sq; (10.0 * es(v[6]), 0.0) }
                    // N: depth alpha got exit se up1 up2 cut truth ply
                    "turn" => { if v[3] == 2 { continue } yes((v[8] > v[1]) != (v[2] > v[1])) }
                    "null" => { if v[3] != 2 || v[2] <= v[1] { continue } yes(v[8] <= v[1]) }
                    "draw" => yes(v[1] == 1),
                    _ => panic!("task?") };
                rows.push((a, 0)); t.push(y); w.push(ww);
            }
            let f = |g: &dyn Fn(&Rec) -> f32| rows.iter().map(|x| g(&r[x.0])).collect::<Vec<f32>>();
            let none = |a: i32| a.abs() > FAR;
            c.num("men", f(&|x| x.p.men() as f32)); c.num("mat", f(&|x| mat(&x.p) as f32)); c.num("pawns", f(&|x| (x.p.b[0][0] | x.p.b[1][0]).count_ones() as f32)); c.num("queens", f(&|x| (x.p.b[0][4].count_ones() * 3 + x.p.b[1][4].count_ones()) as f32));
            c.num("mover", f(&|x| x.p.last.map_or(9, |l| kind(&x.p, 1, l.1)) as f32));
            match task {
                "turn" | "null" => {
                    for (n, a, b) in [("got-alpha", 2, 1), ("se-alpha", 4, 1), ("imp", 4, 6), ("got-se", 2, 4)] { c.num(n, f(&|x| if none(x.x[a]) || none(x.x[b]) { -30000.0 } else { (x.x[a] - x.x[b]) as f32 })) }
                    c.num("up1", f(&|x| if none(x.x[5]) { -30000.0 } else { (-x.x[5] - x.x[4]) as f32 }));
                    for (n, k) in [("depth", 0), ("exit", 3), ("cut", 7), ("ply", 9), ("got", 2)] { c.num(n, f(&|x| x.x[k] as f32)) }
                }
                "draw" | "eval" => {
                    if task == "draw" { c.num("score", f(&|x| x.x[0] as f32)); c.num("clock", f(&|x| x.x[2] as f32)); }
                    for k in 0..5 { c.num(&format!("own{k}"), f(&|x| x.p.b[0][k].count_ones() as f32)); c.num(&format!("opp{k}"), f(&|x| x.p.b[1][k].count_ones() as f32)); }
                }
                _ => {
                    c.num("depth", f(&|x| x.x[0] as f32)); c.num("ply", f(&|x| x.x[14] as f32));
                    c.num("up1", f(&|x| if none(x.x[7]) { -30000.0 } else { (-x.x[7] - x.x[3]) as f32 })); c.num("up2", f(&|x| if none(x.x[8]) { -30000.0 } else { (x.x[8] - x.x[3]) as f32 }));
                    c.num("sum12", f(&|x| if none(x.x[7]) || none(x.x[8]) { -30000.0 } else { (-x.x[7] - x.x[8]) as f32 }));
                    if task == "filter" { c.num("thr", f(&|x| x.x[3] as f32)); c.num("mat-thr", f(&|x| (mat(&x.p) - x.x[3]) as f32)); }
                    else { for (n, a, b) in [("se-thr", 4, 3), ("se-beta", 4, 2), ("corr", 5, 6), ("bound", 4, 5)] { c.num(n, f(&|x| (x.x[a] - x.x[b]) as f32)) } for (n, k) in [("se", 4), ("improving", 9), ("ttd", 13)] { c.num(n, f(&|x| x.x[k] as f32)) } }
                }
            }
            if task == "eval" { today = Some(f(&|x| x.x[15] as f32)) }
            if task == "pawns" { lits = PAWNS.iter().map(|k| NAMES.iter().position(|n| n == k).unwrap() as u8).collect() }
        }
    }
    let root: Vec<u32> = rows.iter().map(|x| r[x.0].root).collect();
    let y = Y { loss, t, grp: rows.iter().map(|x| x.0 as u32).collect(), part: root.iter().map(|&x| part(x)).collect(), root };
    let mk = |o: Option<&[usize]>| if moves { move_src(r, &lit, &rows, o) } else { board_src(r, &lit, &rows, o) };
    let cost = if moves { rows.iter().map(|x| r[x.0].items[x.1][11] as f32 / 1000.0).collect() } else { vec![] };
    Task { y, cheap: c, src: mk(None), shuf: mk(Some(&q)), lits, steps: !moves, w, rank, today, cost }
}

fn shuf_copy(s: &Src) -> Src { match s { Src::Moves { t, f, k } => Src::Moves { t: t.clone(), f: f.clone(), k: k.clone() }, Src::Boards { m, reg } => Src::Boards { m: m.clone(), reg: reg.clone() } } }

fn lit_cols(s: &Src, lits: &[u8], c: &mut Cols) {
    match s {
        Src::Moves { t, f, .. } => for &l in lits { c.bits(&format!("to:{}", NAMES[l as usize]), t[l as usize].clone()); c.bits(&format!("from:{}", NAMES[l as usize]), f[l as usize].clone()) },
        Src::Boards { m, reg } => for v in 0..2 { for &l in lits { for g in 0..2 { let x = &m[l as usize][v]; c.bits(&format!("{}{}{}", ["", "opp:"][v], ["", "K:"][g], NAMES[l as usize]), par(x.len(), |i| (x[i] & reg[i][v][g]).count_ones().min(63) as u8)) } } },
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect(); let task = a[0].as_str(); let max = a.get(2).map_or(usize::MAX, |v| v.parse().unwrap());
    let want = match if task != "eval" { task.trim_start_matches('e') } else { task } { "order" | "blank" | "late" | "none" | "first" => b'M', "policy" => b'P', "qcap" => b'C', "turn" | "null" => b'N', "draw" => b'G', _ => b'V' };
    let clock = std::time::Instant::now();
    let recs: Vec<Rec> = if want == b'G' { draws(&a[1], max) } else { a[1].split(',').flat_map(|f| read(f, want, max, if want != b'V' { 2 } else { (task == "blow") as i32 })).collect() };
    // `e` before a task: the base is what the engine reads today, a linear sum of its tables, and gates stay on one square.
    let apart = task.starts_with('e') && task != "eval"; let task = if apart { &task[1..] } else { task };
    let Task { mut y, cheap, src, shuf, lits, steps, w, rank, today, cost } = build(task, &recs);
    let n = y.n(); let cnt = |p: u8| y.part.iter().filter(|q| **q == p).count(); let roots: std::collections::HashSet<u32> = y.root.iter().cloned().collect();
    println!("== {task}: {} records, {n} rows ({} fit, {} tune, {} test), {} roots, positives {:.2}%", recs.len(), cnt(0), cnt(1), cnt(2), roots.len(), 100.0 * y.t.iter().filter(|t| **t > 0.0).count() as f64 / n as f64); let engine_cols: Vec<Vec<f32>> = if apart {
        let f = |x: i32| (x as f32 / 100.0).clamp(-6.0, 6.0); let mut c: Vec<Vec<f32>> = vec![vec![]; match want { b'M' => 7, b'C' => 4, b'N' => 3, _ => 0 }];
        let mut put = |v: &[f32]| for (k, v) in v.iter().enumerate() { c[k].push(*v) };
        for x in &recs { match want {
            b'M' => if used(task, x) { for i in &x.items { if i[9] != 2 { put(&[i[1] as f32 / 16384.0, i[2] as f32 / 16384.0, (i[1] > 0 || i[2] > 0) as u8 as f32, (i[4] == 1) as u8 as f32, (i[4] == 2) as u8 as f32, (i[4] == 3) as u8 as f32, i[7] as f32]) } } },
            b'C' => for i in &x.items { let (a, v) = (i[3] as i32, i[2] as i32); put(&[f(x.x[3] + v - a), f(x.x[3] - a), i[1] as f32 / 16384.0, (x.x[3] + v > a) as u8 as f32]) },
            b'N' => if x.x[3] != 2 { let d = x.x[4] - x.x[1]; put(&[f(d), f(d.abs()), x.x[0] as f32]) },
            _ => {} } }
        c } else { vec![] };
    drop(recs);
    let zero = vec![0f32; n]; let mut base_w: Vec<f64> = vec![]; let (mut cs, imp) = trees(&y, &cheap, &zero, 200);
    if apart {
        println!("trees on all cheap things: loss {:.5}, tried before the good one {:.3}", y.mean(&cs, 2), if !rank { 0.0 } else { ratio(&by_root(&tries(&y, &cs)).values().cloned().collect::<Vec<_>>()).0 / 100.0 });
        let w = linear(&y, &engine_cols, &zero, 1.0); println!("engine's sum: {:.3?}", w.1); cs = w.0; base_w = w.1;
    }
    let mut o: Vec<usize> = (0..imp.len()).collect(); o.sort_by(|&a, &b| imp[b].total_cmp(&imp[a]));
    println!("cheap: loss {:.5} (constant {:.5}); {}", y.mean(&cs, 2), y.mean(&linear(&y, &[], &zero, 1.0).0, 2), o.iter().take(8).map(|&i| format!("{} {:.0}%", cheap.name[i], imp[i] * 100.0)).collect::<Vec<_>>().join(", "));
    let base_tries = tries(&y, &cs);
    let report = |tag: &str, y: &Y, s: &[f32]| {
        let (g, l, u) = y.gain(&cs, s); print!("{tag:10} {g:+.2}% [{l:+.2}, {u:+.2}] (tune {:+.2}%)", 100.0 * (1.0 - y.mean(s, 1) / y.mean(&cs, 1)));
        if rank {
            let t = tries(y, s); let v: Vec<(f64, f64)> = by_root(&t).values().cloned().collect();
            let d: Vec<Trip> = t.iter().zip(&base_tries).map(|(a, b)| (a.0, b.2, a.2 - b.2)).collect(); let d = ratio(&by_root(&d).values().cloned().collect::<Vec<_>>());
            print!("  tried before the good one {:.3} ({:+.1}% [{:+.1}, {:+.1}]), first {:.1}%", ratio(&v).0 / 100.0, d.0, d.1, d.2, 100.0 * t.iter().filter(|t| t.2 < 0.6).count() as f64 / t.len() as f64)
        } else if y.loss == Loss::Logit { print!("  droppable at 1% lost {:.1}%, at 5% {:.1}%", dropped(y, s, &w, 0.01), dropped(y, s, &w, 0.05)) }
        if task == "filter" {
            // Decisions that can be made without the net (the surest first) while so many of all are wrong.
            let mut v: Vec<(f32, f32)> = (0..n).filter(|&i| y.part[i] == 2).map(|i| (s[i].abs(), ((s[i] > 0.0) != (y.t[i] > 0.0)) as u8 as f32)).collect(); v.sort_by(|a, b| b.0.total_cmp(&a.0));
            for lim in [0.0025, 0.005, 0.01, 0.02] { let (mut bad, mut k) = (0.0, 0); for (i, x) in v.iter().enumerate() { bad += x.1; if bad <= lim * v.len() as f32 { k = i + 1 } } print!("  saved at {}% wrong: {:.1}%", lim * 100.0, 100.0 * k as f64 / v.len() as f64) }
        }
        println!("  ({:.0}s)", clock.elapsed().as_secs_f64());
        if !rank && y.loss == Loss::Logit { show_caught("caught", y, &cs, s, &w) }
    };
    if task == "eval" { let mut c = Cols::new(); c.num("hand", today.clone().unwrap()); let h = trees(&y, &c, &zero, 200).0; report("hand-eval", &y, &h); c.num("men", (0..n).map(|i| cheap.c[0][i] as f32).collect()); report("hand+men", &y, &trees(&y, &c, &zero, 200).0); }
    else if let Some(t) = &today { if rank { print!("today     "); report("", &y, t) } else { println!("today's order"); show_caught("", &y, &cs, t, &w) } }
    report("cheap", &y, &cs);
    let only: Vec<&str> = a.get(3).map_or(vec!["ceil", "circ", "fam", "shuf", "plant"], |v| v.split(',').collect());
    if only.contains(&"ceil") {
        let mut c = Cols { c: cheap.c.clone(), name: cheap.name.clone() }; lit_cols(&src, &lits, &mut c); let (s, imp) = trees(&y, &c, &zero, 300); report("ceiling", &y, &s);
        let mut o: Vec<usize> = (0..imp.len()).collect(); o.sort_by(|&a, &b| imp[b].total_cmp(&imp[a])); println!("  {}", o.iter().take(24).map(|&i| format!("{} {:.1}", c.name[i], imp[i] * 100.0)).collect::<Vec<_>>().join(", "));
    }
    let pool = |s: Src| Pool { src: s, lits: lits.clone(), steps, apart };
    let trunc = |p: &mut Pool| match &mut p.src { Src::Moves { t, .. } => t.truncate(L), Src::Boards { m, .. } => m.truncate(L) };
    let many = std::env::var("LAB_N").map_or(64, |v| v.parse().unwrap()); let mut p = pool(if std::env::var("LAB_SHUF").is_ok() { println!("CIRCUITS FROM OTHER POSITIONS (control)"); shuf_copy(&shuf) } else { src }); p.apart = apart;
    if only.contains(&"cost") {
        // Order by chance of a cut for its price: gates for the log of the price too.
        let mut m = cost.clone(); let mut i = 0; while i < n { let mut j = i + 1; while j < n && y.grp[j] == y.grp[i] { j += 1 } let a = cost[i..j].iter().sum::<f32>() / (j - i) as f32; for k in i..j { m[k] -= a } i = j }
        let yc = Y { loss: Loss::Sq, t: m, grp: y.grp.clone(), part: y.part.clone(), root: y.root.clone() };
        let (c0, w0) = linear(&yc, &engine_cols, &zero, 1.0); println!("price: engine's columns take {:.1}% of the spread", 100.0 * (1.0 - yc.mean(&c0, 2) / yc.mean(&zero, 2)));
        let mut cs2 = c0.clone(); let (gc, wc) = p.grow(&yc, &c0, many, false, &[8, 24, many], 4, |k, s| { println!("price with {k} gates: {:.1}%", 100.0 * (1.0 - yc.mean(s, 2) / yc.mean(&zero, 2))); cs2 = s.to_vec() }); trunc(&mut p);
        let mut ps = cs.clone(); let (gp, wp) = p.grow(&y, &cs, many, false, &[8, 24, many], 1, |k, s| { report(&format!("circ-{k}"), &y, s); ps = s.to_vec() }); trunc(&mut p);
        let spent = |s: &[f32]| -> Vec<Trip> { let mut v = vec![]; let mut a = 0; while a < n { let mut b = a + 1; while b < n && y.grp[b] == y.grp[a] { b += 1 } if y.part[a] == 2 { let best = (a..b).filter(|&i| y.t[i] > 0.0).max_by(|&i, &j| s[i].total_cmp(&s[j])).unwrap(); let all: f32 = (a..b).map(|i| cost[i].exp()).sum(); v.push((y.root[a], 1.0, ((cost[best].exp() + (a..b).filter(|&i| y.t[i] <= 0.0 && s[i] > s[best]).map(|i| cost[i].exp()).sum::<f32>()) / all) as f64)) } a = b } v };
        let td = today.clone().unwrap(); let mixd = |b: f32| -> Vec<f32> { ps.iter().zip(&cs2).map(|(p, c)| p - b * c).collect() }; let base = spent(&td);
        let or: Vec<f32> = (0..n).map(|i| if y.t[i] > 0.0 { 100.0 } else { 0.0 } - cost[i]).collect();
        for (k, s) in [("today", td.clone()), ("engine's sum", cs.clone()), ("chance", ps.clone()), ("chance / price^0.5", mixd(0.5)), ("chance / price", mixd(1.0)), ("cheapest first", cs2.iter().map(|c| -c).collect()), ("perfect", or)] {
            let t = spent(&s); let v: Vec<_> = by_root(&t).values().cloned().collect(); let d: Vec<Trip> = t.iter().zip(&base).map(|(a, b)| (a.0, b.2, a.2 - b.2)).collect(); let d = ratio(&by_root(&d).values().cloned().collect::<Vec<_>>());
            println!("  work until the cut, share of all quiets' work, by {k:20} {:.2}% ({:+.1}% [{:+.1}, {:+.1}])", ratio(&v).0, d.0, d.1, d.2);
        }
        if let Ok(o) = std::env::var("LAB_OUT") { for b in [0.0, 0.5, 1.0] {
            let mut t = format!("B{}\nC 0\n", base_w.iter().zip(&w0).map(|(p, c)| format!(" {:.5}", p - b * c)).collect::<String>());
            for (g, w) in gp.iter().zip(&wp).map(|(g, w)| (g, *w)).chain(gc.iter().zip(&wc).map(|(g, w)| (g, -b * w))) { if w != 0.0 { t += &format!("G {:.5} {} {} {}{}\n", w, g.tab, g.view, g.region, g.i.iter().map(|i| format!(" {} {} {}", i.lit, i.step, i.place)).collect::<String>()) } } std::fs::write(format!("{o}-{b}.txt"), t).unwrap() } }
        for (i, g) in gc.iter().enumerate().take(12) { println!("  price {:+.3} {}", wc[i], g.show()) }
    }
    if only.contains(&"soft") { if let Src::Moves { t, f, k } = &p.src { let c: Vec<&Vec<u8>> = lits.iter().map(|&l| &t[l as usize]).chain(lits.iter().map(|&l| &f[l as usize])).chain(k).collect(); soft::run(&y, &cs, &c, 4) } }
    if only.contains(&"circ") {
        let mut last = cs.clone(); let (g, wt) = p.grow(&y, &cs, many, false, &[8, 24, 64, many], 1, |k, s| { report(&format!("circ-{k}"), &y, s); last = s.to_vec() });
        if apart && y.loss == Loss::Logit {
            let mut v: Vec<(f32, f32)> = (0..n).filter(|&i| y.part[i] == 2).map(|i| (last[i], w[i])).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0)); let all: f32 = v.iter().map(|x| x.1).sum(); let mut c = 0.0; let mut j = 0;
            for lim in [0.002, 0.005, 0.01, 0.02, 0.05] { while j < v.len() && c + v[j].1 <= lim * all { c += v[j].1; j += 1 } println!("threshold {:.0} loses {}% of the good, drops {:.1}% of all", 100.0 * v[j.min(v.len() - 1)].0, lim * 100.0, 100.0 * j as f64 / v.len() as f64) }
            for q in [0.5, 0.7, 0.8, 0.9, 0.95, 0.98] { println!("quantile {q}: {:.0}", 100.0 * v[(q * v.len() as f64) as usize].0) }
        }
        for (i, g) in g.iter().enumerate() { println!("  g{i} {:+.3} {}", wt[i], g.show()) } println!("  const {:+.3}", wt[g.len()]);
        if let Ok(o) = std::env::var("LAB_OUT") { let mut t = format!("B{}\nC {:.5}\n", base_w.iter().map(|w| format!(" {w:.5}")).collect::<String>(), wt[g.len()] + base_w.last().unwrap_or(&0.0)); for (i, g) in g.iter().enumerate() { t += &format!("G {:.5} {} {} {}{}\n", wt[i], g.tab, g.view, g.region, g.i.iter().map(|i| format!(" {} {} {}", i.lit, i.step, i.place)).collect::<String>()) } std::fs::write(o, t).unwrap() }
 trunc(&mut p);
    }
    if only.contains(&"fam") { let (g, wt) = p.grow(&y, &cs, 8, true, &[1, 3, 8], 2, |k, s| report(&format!("fam-{k}x8"), &y, s)); for (i, g) in g.iter().enumerate() { println!("  f{i} {} {}", g.show(), wt[i * 8..i * 8 + 8].iter().map(|v| format!("{v:+.2}")).collect::<Vec<_>>().join(" ")) } }
    if only.contains(&"shuf") { let mut q = pool(shuf); q.grow(&y, &cs, 24, false, &[8, 24], 1, |k, s| report(&format!("shuf-{k}"), &y, s)); }
    if only.contains(&"plant") {
        // A hidden gate of three literals drawn at random, not too rare, moves the log odds by one (squared loss: by 0.2 of a spread).
        let mut r = Rng(77); let mv = matches!(p.src, Src::Moves { .. });
        let (g, z) = loop {
            let mut g = Gate { tab: 128, view: r.n(2) as u8 * !mv as u8, ..Default::default() }; g.view = if mv { 0 } else { g.view & 1 };
            for j in 0..3 { g.i[j] = In { lit: lits[r.n(lits.len())], step: 0, place: if mv && j == 2 { 1 } else { 0 } } }
            let z = p.outputs(&g, n).swap_remove(0); let m = z.iter().filter(|v| **v > 0.0).count() as f64 / n as f64; if m > 0.05 && m < 0.3 { break (g, z) }
        };
        let m = z.iter().sum::<f32>() / n as f32; let sd = (z.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / n as f32).sqrt();
        let e: Vec<f32> = z.iter().map(|v| (v - m) / if mv { 1.0 } else { sd }).collect(); let truth: Vec<f32>;
        match y.loss {
            Loss::Sq => { let l = y.mean(&cs, 2).sqrt() as f32; truth = (0..n).map(|i| cs[i] + 0.2 * l * e[i]).collect(); for i in 0..n { y.t[i] += 0.2 * l * e[i] } }
            Loss::Logit => { let k = if mv { 1.0 } else { 0.5 }; truth = (0..n).map(|i| cs[i] + k * e[i]).collect(); for i in 0..n { y.t[i] = (r.f() < sig(truth[i] as f64)) as u8 as f32 } }
            Loss::Soft => {
                truth = (0..n).map(|i| cs[i] + e[i]).collect(); let mut a = 0;
                while a < n {
                    let mut b = a + 1; while b < n && y.grp[b] == y.grp[a] { b += 1 }
                    let m = truth[a..b].iter().cloned().fold(f32::MIN, f32::max); let t: Vec<f64> = truth[a..b].iter().map(|v| ((v - m) as f64).exp()).collect();
                    let mut u = r.f() * t.iter().sum::<f64>(); for i in a..b { y.t[i] = 0.0 } let mut j = 0; while j + 1 < t.len() && u > t[j] { u -= t[j]; j += 1 } y.t[a + j] = 1.0; a = b
                }
            }
        }
        println!("planted {}", g.show()); let best = y.gain(&cs, &truth); println!("  possible {:+.2}% [{:+.2}, {:+.2}]", best.0, best.1, best.2);
        p.grow(&y, &cs, 24, false, &[8, 24], 3, |k, s| { let g = y.gain(&cs, s); println!("  found by {k}: {:+.2}% [{:+.2}, {:+.2}] = {:.0}% of it", g.0, g.1, g.2, 100.0 * g.0 / best.0) });
    }
}

/// Text of the datagen: endings of ten men or fewer, one side ahead by 100 to 600; label = drawn in the end.
fn draws(path: &str, max: usize) -> Vec<Rec> {
    use std::io::BufRead; let mut out = vec![]; let (mut game, mut ply) = (0u32, 0); let mut r = Rng(3);
    for f in path.split(',') { for l in std::io::BufReader::new(std::fs::File::open(f).unwrap()).lines() {
        let l = l.unwrap(); let mut w = l.split('|'); let fen = w.next().unwrap(); let s: i32 = w.next().unwrap().trim().parse().unwrap(); let res: f32 = w.next().unwrap().trim().parse().unwrap();
        let v: Vec<&str> = fen.split_whitespace().collect(); let now = v[5].parse::<i32>().unwrap() * 2 + (v[1] == "b") as i32; if now <= ply { game += 1 } ply = now;
        if v[0].bytes().filter(|b| b.is_ascii_alphabetic()).count() > 10 || !(100..=600).contains(&s.abs()) || r.n(3) != 0 { continue }
        let mut b = [[0u64; 6]; 2]; let (mut rk, mut fl) = (7, 0);
        for ch in v[0].bytes() { match ch { b'/' => { rk -= 1; fl = 0 } b'1'..=b'8' => fl += (ch - b'0') as u32, _ => { let k = b"pnbrqk".iter().position(|x| *x == ch.to_ascii_lowercase()).unwrap(); b[ch.is_ascii_lowercase() as usize][k] |= 1 << (rk * 8 + fl); fl += 1 } } }
        let p = Pos { b, last: None }; let p = if s < 0 { p.turned() } else { p }; // the side ahead looks up the board
        let mut x = [0; 24]; x[0] = s.abs(); x[1] = (res == 0.5) as i32; x[2] = v[4].parse().unwrap(); x[3] = ((v[1] == "w") == (s > 0)) as i32;
        out.push(Rec { kind: b'G', root: game, p, x, items: vec![] }); if out.len() >= max { return out }
    } }
    out
}
