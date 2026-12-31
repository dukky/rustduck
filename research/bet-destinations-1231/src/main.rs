//! Bet 5 of 31 December 2026: do counts of whole-board masks know something that today's net does not?
//! `sample OUT REC < own.txt`   positions of our own text and Lc0's records -> OUT.pos, OUT.fen
//! `run DIR ARM...`             chooses, fits and applies the arms; see docs/bet-destinations-2026-12-31.md
mod board;
mod cot;
mod fit;
mod head;
use board::*;
use std::io::{BufRead, BufWriter, Read, Write};

/// One stored position: 12 boards are kept as they are, 112 bytes a row.
#[derive(Clone, Copy)]
pub struct Row { pub p: Pos, pub score: i16, pub res: u8, pub src: u8, pub part: u8, pub game: u32 }

fn sample(a: &[String]) {
    let judged: std::collections::HashSet<u64> = a[2..].iter().flat_map(|f| std::fs::read_to_string(f).unwrap().lines().map(|l| hash(&from_fen(l))).collect::<Vec<_>>()).collect();
    let mut seen = judged.clone();
    let (mut n, mut dup, mut hit) = ([0usize; 2], 0, 0);
    let mut pos = BufWriter::new(std::fs::File::create(format!("{}.pos", a[0])).unwrap());
    let mut fen = BufWriter::new(std::fs::File::create(format!("{}.fen", a[0])).unwrap());
    let mut rng = 1u64; let mut game = 0u32;
    let mut put = |p: Pos, score: i32, res: u8, src: u8, game: u32, one_in: u64, block: u64| {
        rng = mix(rng);
        if rng % one_in != 0 || score.abs() > 2500 || tactical(&p).0 { return }
        let h = hash(&p);
        if judged.contains(&h) { hit += 1 }
        if !seen.insert(h) { dup += 1; return }
        let part = match mix(block ^ 77 ^ (src as u64) << 40) % 10 { 0..=7 => 0u8, 8 => 1, _ => 2 };
        for b in p.bb.iter().flatten() { pos.write_all(&b.to_le_bytes()).unwrap() }
        pos.write_all(&(score as i16).to_le_bytes()).unwrap();
        pos.write_all(&[res, src, part, p.stm, 0, 0]).unwrap(); pos.write_all(&(game as u64).to_le_bytes()).unwrap();
        writeln!(fen, "{}", to_fen(&p)).unwrap();
        n[src as usize] += 1;
    };
    // Lc0 records: parts are blocks of 100,000 records (positions left out can make one game look like two), and 400 records in a row
    // count as one for the intervals. About a new game where more than four squares differ, a man appears or the result changes.
    let mut f = std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(&a[1]).unwrap());
    let mut r = [0u8; 32]; let mut last = Pos::default(); let mut lres = 9; let mut at = 0u64;
    while f.read_exact(&mut r).is_ok() {
        let occ = u64::from_le_bytes(r[..8].try_into().unwrap()); let mut p = Pos::default(); let (mut x, mut i) = (occ, 0);
        while x != 0 { let c = r[8 + i / 2] >> (4 * (i % 2)) & 15; p.bb[(c >> 3) as usize][(c & 7) as usize] |= x & x.wrapping_neg(); x &= x - 1; i += 1 }
        p.stm = r[27];
        let s = i16::from_le_bytes([r[24], r[25]]) as i32; let res = r[26];
        let diff = (0..12).fold(0, |m, i| m | (p.bb[i / 6][i % 6] ^ last.bb[i / 6][i % 6])).count_ones();
        let o = |p: &Pos| p.bb.iter().flatten().fold(0u64, |m, v| m | v).count_ones();
        if diff > 8 || o(&p) > o(&last) || res != lres { game += 1 }
        last = p; lres = res; at += 1;
        put(p, if p.stm == 1 { -s } else { s }, if p.stm == 1 { 2 - res } else { res }, 1, (at / 400) as u32, 3, at / 100_000);
    }
    println!("lc0 games about {game}"); game = 1 << 20; let first = game;
    let mut ply = 0;
    for l in std::io::stdin().lock().lines() {
        let l = l.unwrap(); let mut w = l.split('|'); let fen = w.next().unwrap(); let s: i32 = w.next().unwrap().trim().parse().unwrap(); let res: f32 = w.next().unwrap().trim().parse().unwrap();
        let p = from_fen(fen); let now = fen.split_whitespace().nth(5).unwrap().parse::<i32>().unwrap() * 2 + p.stm as i32;
        if now <= ply { game += 1 } ply = now;
        let res = (res * 2.0) as u8;
        put(p, if p.stm == 1 { -s } else { s }, if p.stm == 1 { 2 - res } else { res }, 0, game, 35, game as u64);
    }
    println!("own games {}; kept own {} lc0 {}; repeated {dup}, of them judged {hit}", game - first, n[0], n[1]);
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a[0].as_str() {
        "sample" => sample(&a[1..]),
        "cot" => cot::run(&a[1..]),
        "headfens" => head::fens(&a[1..]),
        "head" => head::run(&a[1..]),
        "check" => cot::check(),
        "run" => fit::run(&a[1..]),
        // Material alone as the value to start from (question 2).
        "mat" => for l in std::fs::read_to_string(&a[1]).unwrap().lines() { let p = from_fen(l); let m = |c: usize| [100, 320, 330, 500, 950].iter().zip(&p.bb[c]).map(|(v, b)| v * b.count_ones() as i32).sum::<i32>(); println!("{}", m(p.stm as usize) - m(p.stm as usize ^ 1)) },
        "tact" => for l in std::fs::read_to_string(&a[1]).unwrap().lines() { println!("{}", tactical(&from_fen(l)).1 as u8) },
        "show" => { let p = from_fen(&a[1]); for x in 0..2 { let (l, r) = literals(&p, x); println!("side {x}: regions {:?}", r.map(|m| m.count_ones())); for (i, m) in l.iter().enumerate() { println!("{:6} {:016x} {:?}", NAMES[i], m, r.map(|q| (q & m).count_ones())) } } }
        _ => panic!("?"),
    }
}
