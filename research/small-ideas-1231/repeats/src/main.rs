//! How often does the net see the same board in the training data? Reads every position of the listed files, keeps
//! those whose hash falls in one slice of N, sorts them and counts. A board counts as the same when the net's input is
//! the same: seen from the side to move, mirrored so that its king stands on files e to h (the counters, castling
//! and en passant are not in the data at all).
//!   repeats <N> <slice> <threads> <list: "group path" a line>    |    repeats test
use nnue_trainer::packed::{is_packed, PackedFile};
use nnue_trainer::Rec;
use std::collections::BTreeMap;
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileExt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

extern "C" {
    fn posix_fadvise(fd: i32, off: i64, len: i64, advice: i32) -> i32;
}
/// Leaves the page cache as it was: the training next door lives on it.
fn done_with(f: &File, off: u64, len: u64) {
    unsafe { posix_fadvise(f.as_raw_fd(), off as i64, len as i64, 4) };
}

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
struct Keys([[[u64; 64]; 16]; 4]);
impl Keys {
    fn new() -> Self {
        let mut t = [[[0u64; 64]; 16]; 4];
        for v in 0..4 { for p in 0..16 { for s in 0..64 {
            // the piece as seen after turning the board: colour bit flips with it
            let (sq, pc) = (s ^ if v & 1 == 1 { 56 } else { 0 } ^ if v & 2 == 2 { 7 } else { 0 }, p ^ if v & 1 == 1 { 8 } else { 0 });
            t[v][p][s] = mix(0x9e3779b97f4a7c15u64.wrapping_mul(1 + (pc * 64 + sq) as u64));
        } } }
        Keys(t)
    }
    /// (key, men, occupancy)
    #[inline]
    fn key(&self, r: &Rec) -> (u64, u32, u64) {
        let occ = u64::from_le_bytes(r[..8].try_into().unwrap());
        let nibs = u128::from_le_bytes(r[8..24].try_into().unwrap());
        let black = r[27] & 1;
        let own = 5u8 | black << 3;
        let (mut o, mut n, mut file) = (occ, nibs, 0);
        while o != 0 {
            if n as u8 & 15 == own { file = o.trailing_zeros() & 7; }
            o &= o - 1; n >>= 4;
        }
        let t = &self.0[(black as usize) | if file < 4 { 2 } else { 0 }];
        let (mut o, mut n, mut k) = (occ, nibs, 0u64);
        while o != 0 {
            k ^= t[(n as u8 & 15) as usize][o.trailing_zeros() as usize];
            o &= o - 1; n >>= 4;
        }
        (mix(k), occ.count_ones(), occ)
    }
}

// what is kept: score (side to move) 16 | result 2 | group 4 | men-1 5 | index in its game 8 (at most 253; 254 = unknown) | game 24
fn pack(r: &Rec, group: u64, men: u32, idx: u64, game: u64) -> u64 {
    let (mut s, mut w) = (i16::from_le_bytes([r[24], r[25]]) as i32, r[26] as u64);
    if r[27] & 1 == 1 { s = -s; w = 2 - w; }
    (s.clamp(-32767, 32767) as i16 as u16 as u64) | w << 16 | group << 18 | (men as u64 - 1) << 22 | idx << 27 | (game & 0xff_ffff) << 35
}
#[derive(Clone, Copy)]
struct E(u64, u64);
impl E {
    fn prob(self) -> f64 { 1.0 / (1.0 + (-(self.1 as u16 as i16 as f64) / 400.0).exp()) }
    fn res(self) -> f64 { (self.1 >> 16 & 3) as f64 / 2.0 }
    fn group(self) -> usize { (self.1 >> 18 & 15) as usize }
    fn men(self) -> usize { (self.1 >> 22 & 31) as usize + 1 }
    fn idx(self) -> usize { (self.1 >> 27 & 255) as usize }
    fn game(self) -> u64 { self.1 >> 35 & 0xff_ffff }
}
struct Walk { prev: u64, res: u8, idx: u64, game: u64 }
impl Walk {
    fn new(seed: u64) -> Self { Walk { prev: 0, res: 9, idx: 0, game: mix(seed) } }
    /// Games follow one another without a mark: a new one has more men, another result or a very different board.
    fn step(&mut self, r: &Rec, occ: u64, men: u32) {
        if men > self.prev.count_ones() || r[26] != self.res || (occ ^ self.prev).count_ones() > 10 { self.idx = 0; self.game = self.game.wrapping_add(1); }
        else { self.idx = (self.idx + 1).min(253); }
        self.prev = occ; self.res = r[26];
    }
}

enum Src { Packed(PackedFile, File), Flat(File, u64) }

fn collect(files: &[(usize, String)], n: u64, slice: u64, threads: usize) -> (Vec<E>, Vec<u64>) {
    let src: Vec<Src> = files.iter().map(|(_, p)| {
        let path = std::path::Path::new(p);
        let f = File::open(path).expect(p);
        if is_packed(path) { Src::Packed(PackedFile::open(path).unwrap(), f) } else { let l = f.metadata().unwrap().len(); Src::Flat(f, l / 32) }
    }).collect();
    const FLAT: u64 = 1 << 16;
    let jobs: Vec<(usize, usize)> = src.iter().enumerate().flat_map(|(i, s)| {
        let c = match s { Src::Packed(p, _) => p.chunks.len(), Src::Flat(_, l) => l.div_ceil(FLAT) as usize };
        (0..c).map(move |j| (i, j))
    }).collect();
    let all_pos: u64 = src.iter().map(|s| match s { Src::Packed(p, _) => p.positions, Src::Flat(_, l) => *l }).sum();
    let cap = (all_pos / n) as usize * 21 / 20 + 1000;
    eprintln!("{all_pos} positions, {} jobs", jobs.len());
    let next = AtomicUsize::new(0);
    let all: Mutex<(Vec<E>, Vec<u64>)> = Mutex::new((Vec::with_capacity(cap), vec![0; 16]));
    let keys = Keys::new();
    let t0 = std::time::Instant::now();
    std::thread::scope(|s| {
        for _ in 0..threads { s.spawn(|| {
            let (mut recs, mut buf, mut out, mut total): (Vec<Rec>, Vec<u8>, Vec<E>, Vec<u64>) = (Vec::new(), Vec::new(), Vec::new(), vec![0; 16]);
            loop {
                let j = next.fetch_add(1, Ordering::Relaxed);
                if j % 20000 == 0 { eprintln!("{j}/{} {:.0}s", jobs.len(), t0.elapsed().as_secs_f64()); }
                let Some(&(i, c)) = jobs.get(j) else { break };
                recs.clear();
                let group = files[i].0;
                let flat = match &src[i] {
                    Src::Packed(p, f) => { p.read_chunk(f, c, &mut buf, &mut recs).unwrap(); done_with(f, p.chunks[c].offset, 20 + p.chunks[c].len as u64); false }
                    Src::Flat(f, l) => {
                        let (a, b) = (c as u64 * FLAT, ((c as u64 + 1) * FLAT).min(*l));
                        buf.resize((b - a) as usize * 32, 0);
                        f.read_exact_at(&mut buf, a * 32).unwrap(); done_with(f, a * 32, buf.len() as u64);
                        recs.extend(buf.chunks_exact(32).map(|r| <Rec>::try_from(r).unwrap())); true
                    }
                };
                total[group] += recs.len() as u64;
                let mut w = Walk::new((i as u64) << 32 | c as u64);
                for r in &recs {
                    let (k, men, occ) = keys.key(r);
                    if !flat { w.step(r, occ, men); }
                    if k % n == slice { out.push(E(k, pack(r, group as u64, men, if flat { 254 } else { w.idx }, w.game))); }
                }
                if out.len() > 1 << 20 { all.lock().unwrap().0.append(&mut out); }
            }
            let mut g = all.lock().unwrap();
            g.0.append(&mut out);
            for (a, b) in g.1.iter_mut().zip(&total) { *a += b; }
        }); }
    });
    let (mut v, t) = all.into_inner().unwrap();
    v.sort_unstable_by_key(|e| e.0);
    (v, t)
}

#[derive(Default, Clone)]
struct Bin { n: f64, single: f64, two: f64, ten: f64, more: f64, excess: f64 }
impl Bin {
    /// `c` copies of this board; a copy too many is 1 - 1/c of every one of them
    fn add(&mut self, c: usize) {
        self.n += 1.0; self.excess += 1.0 - 1.0 / c as f64;
        *(match c { 1 => &mut self.single, 2 => &mut self.two, 3..=10 => &mut self.ten, _ => &mut self.more }) += 1.0;
    }
    fn line(&self, name: &str) {
        let p = |x: f64| 100.0 * x / self.n.max(1.0);
        println!("{name:26} {:12.0} | {:6.2} {:6.2} {:6.2} {:6.2} | removed {:6.2}%", self.n, p(self.single), p(self.two), p(self.ten), p(self.more), p(self.excess));
    }
}
/// Mean spread inside groups of copies: sums of (n, squares about the mean / (c-1) * c) for score and result.
#[derive(Default, Clone)]
struct Var { n: f64, s: f64, r: f64, ts: f64, ts2: f64, tr: f64, tr2: f64 }

fn report(v: &[E], names: &[String]) {
    let g = names.len();
    let (mut own, mut whole) = (vec![Bin::default(); g], vec![Bin::default(); g + 1]);
    let mut also = vec![vec![0f64; g]; g];
    let (mut by_idx, mut by_men): (BTreeMap<(usize, usize), Bin>, BTreeMap<(usize, usize), Bin>) = Default::default();
    let mut late = vec![Bin::default(); g + 1];
    let mut same_game = vec![0f64; g];
    let mut var: BTreeMap<(usize, usize), Var> = Default::default(); // (group, 2 | 3 to 10 | more)
    let mut hist = [0f64; 8]; // boards with at least 2, 3, 5, 10, 30, 100, 1000 copies
    let mut top: Vec<(usize, usize)> = Vec::new();
    let idxbin = |i: usize| match i { 254 => 99, 0..=3 => 0, 4..=7 => 4, 8..=11 => 8, 12..=15 => 12, 16..=23 => 16, 24..=39 => 24, 40..=79 => 40, _ => 80 };
    let menbin = |m: usize| match m { 32 => 32, 30..=31 => 30, 27..=29 => 27, 23..=26 => 23, 16..=22 => 16, 11..=15 => 11, 7..=10 => 7, _ => 2 };
    let mut a = 0;
    while a < v.len() {
        let mut b = a + 1;
        while b < v.len() && v[b].0 == v[a].0 { b += 1; }
        let grp = &v[a..b];
        let c = b - a;
        for (h, m) in hist.iter_mut().zip([1, 2, 3, 5, 10, 30, 100, 1000]) { if c >= m { *h += 1.0; } }
        if c > 1000 { top.push((c, grp[0].men())); }
        let mut per = [0usize; 16];
        for e in grp { per[e.group()] += 1; }
        for e in grp {
            let i = e.group();
            own[i].add(per[i]); whole[i].add(c); whole[g].add(c);
            for j in 0..g { if per[j] > 0 && j != i { also[i][j] += 1.0; } }
            by_idx.entry((i, idxbin(e.idx()))).or_default().add(c);
            by_men.entry((i, menbin(e.men()))).or_default().add(c);
            if e.men() <= 26 { late[i].add(c); late[g].add(c); }
        }
        for i in 0..g {
            if per[i] < 2 { if per[i] == 1 && c == 1 { let e = grp[0]; let w = var.entry((i, 1)).or_default(); w.n += 1.0; w.ts += e.prob(); w.ts2 += e.prob().powi(2); w.tr += e.res(); w.tr2 += e.res().powi(2); } continue; }
            let m: Vec<E> = grp.iter().copied().filter(|e| e.group() == i).collect();
            let k = m.len() as f64;
            let mut games: Vec<u64> = m.iter().map(|e| e.game()).collect();
            games.sort_unstable(); games.dedup();
            if m[0].idx() != 254 { same_game[i] += k - games.len() as f64; }
            let (ms, mr) = (m.iter().map(|e| e.prob()).sum::<f64>() / k, m.iter().map(|e| e.res()).sum::<f64>() / k);
            let w = var.entry((i, match m.len() { 2 => 2, 3..=10 => 3, _ => 11 })).or_default();
            w.n += k;
            w.s += m.iter().map(|e| (e.prob() - ms).powi(2)).sum::<f64>() * k / (k - 1.0);
            w.r += m.iter().map(|e| (e.res() - mr).powi(2)).sum::<f64>() * k / (k - 1.0);
            for e in &m { w.ts += e.prob(); w.ts2 += e.prob().powi(2); w.tr += e.res(); w.tr2 += e.res().powi(2); }
        }
        a = b;
    }
    println!("positions in the slice {}, different boards {:.0}", v.len(), hist[0]);
    println!("boards with at least 2, 3, 5, 10, 30, 100, 1000 copies: {:?}", &hist[1..]);
    println!("\nshare of positions whose board occurs once, twice, 3 to 10, more (%)\n-- counted inside their own source");
    for i in 0..g { own[i].line(&names[i]); }
    println!("-- counted in everything");
    for i in 0..g { whole[i].line(&names[i]); }
    whole[g].line("all");
    println!("-- the same, 26 men or fewer");
    for i in 0..g { late[i].line(&names[i]); }
    late[g].line("all");
    println!("\nshare of the row's positions whose board is also in the column's source (%)");
    for i in 0..g { println!("{:26} {}", names[i], (0..g).map(|j| format!("{:7.2}", 100.0 * also[i][j] / own[i].n.max(1.0))).collect::<String>()); }
    println!("\nby place in the game (kept positions before it), counted in everything");
    for ((i, k), b) in &by_idx { b.line(&format!("{} {}+", names[*i], k)); }
    println!("\nby men on the board (bin's lower end)");
    for ((i, k), b) in &by_men { b.line(&format!("{} {}+", names[*i], k)); }
    println!("\ncopies inside one and the same game, % of the source's positions");
    for i in 0..g { println!("{:26} {:.3}", names[i], 100.0 * same_game[i] / own[i].n.max(1.0)); }
    println!("\nspread inside copies, one source: score as expected result, and result; beside it the spread of all such positions (sd)");
    for ((i, k), w) in &var {
        let sd = |t: f64, t2: f64| (t2 / w.n - (t / w.n).powi(2)).max(0.0).sqrt();
        println!("{:26} {:>2}+ {:11.0} | score {:.4} of {:.4} | result {:.4} of {:.4}", names[*i], k, w.n, (w.s / w.n).sqrt(), sd(w.ts, w.ts2), (w.r / w.n).sqrt(), sd(w.tr, w.tr2));
    }
    top.sort_unstable_by(|a, b| b.cmp(a));
    println!("\nmost frequent boards (copies, men): {:?}", &top[..top.len().min(12)]);
}

fn rec(men: &[(u8, u8)], stm: u8, score: i16, res: u8) -> Rec {
    let mut m = men.to_vec(); m.sort();
    let mut r: Rec = [0; 32];
    let mut occ = 0u64;
    for (i, (sq, p)) in m.iter().enumerate() { occ |= 1 << sq; r[8 + i / 2] |= p << (4 * (i & 1)); }
    r[..8].copy_from_slice(&occ.to_le_bytes()); r[24..26].copy_from_slice(&score.to_le_bytes()); r[26] = res; r[27] = stm; r
}
fn test() {
    let k = Keys::new();
    let a = [(6u8, 5u8), (62, 13), (12, 0), (35, 11)];
    let base = k.key(&rec(&a, 0, 50, 2));
    let flip: Vec<_> = a.iter().map(|&(s, p)| (s ^ 56, p ^ 8)).collect();
    let mirror: Vec<_> = a.iter().map(|&(s, p)| (s ^ 7, p)).collect();
    assert_eq!(base.0, k.key(&rec(&flip, 1, -50, 0)).0);
    assert_eq!(base.0, k.key(&rec(&mirror, 0, 50, 2)).0);
    assert_ne!(base.0, k.key(&rec(&a, 1, 50, 2)).0);
    let mut other = a; other[2].0 = 20;
    assert_ne!(base.0, k.key(&rec(&other, 0, 50, 2)).0);
    let (x, y) = (E(0, pack(&rec(&a, 0, 50, 2), 3, 4, 7, 99)), E(0, pack(&rec(&flip, 1, -50, 0), 3, 4, 7, 99)));
    assert!(x.1 == y.1 && x.group() == 3 && x.men() == 4 && x.idx() == 7 && x.game() == 99 && x.res() == 1.0 && x.prob() > 0.5);
    println!("ok");
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "test" { return test(); }
    let (mut names, mut files) = (Vec::<String>::new(), Vec::new());
    for l in std::fs::read_to_string(&a[3]).unwrap().lines() {
        let (g, p) = l.split_once(' ').unwrap();
        let i = names.iter().position(|n| n == g).unwrap_or_else(|| { names.push(g.into()); names.len() - 1 });
        files.push((i, p.to_string()));
    }
    assert!(names.len() <= 15);
    let (v, total) = collect(&files, a[0].parse().unwrap(), a[1].parse().unwrap(), a[2].parse().unwrap());
    println!("one slice in {} (number {}); positions read:", a[0], a[1]);
    for (n, t) in names.iter().zip(&total) { println!("  {n} {t}"); }
    report(&v, &names);
}
