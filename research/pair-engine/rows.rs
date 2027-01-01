//! Parity with the trainer: an example for `tools/nnue-trainer` of branch net-pairs-0101 (put into its `examples/`).
//! `rows IDS`: reads lines `ROWS FEN | rows of white | rows of black` (the engine's ignored test `chosen::tests::agreement`) and
//! compares them with the trainer's own.
use nnue_trainer::{allpairs, hot};
use std::io::BufRead;

fn main() {
    let ids: Vec<u32> = std::fs::read(std::env::args().nth(1).unwrap()).unwrap().chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect();
    let (mut n, mut all) = (0, 0);
    for l in std::io::stdin().lock().lines().map(|l| l.unwrap()) {
        let Some(l) = l.split("ROWS ").nth(1) else { continue };
        let part: Vec<&str> = l.split('|').collect();
        let (mut rec, mut board, mut s) = ([0u8; nnue_trainer::REC], [None; 64], 56);
        for c in part[0].split(' ').next().unwrap().chars() {
            match c {
                '/' => s -= 16,
                '1'..='8' => s += c as usize - '0' as usize,
                _ => {
                    board[s] = Some("PNBRQK..pnbrqk".find(c).unwrap() as u8);
                    s += 1;
                }
            }
        }
        let (mut occ, mut i) = (0u64, 0);
        for (s, p) in board.iter().enumerate() {
            if let Some(p) = p {
                occ |= 1 << s;
                rec[8 + i / 2] |= p << (4 * (i & 1));
                i += 1;
            }
        }
        rec[..8].copy_from_slice(&occ.to_le_bytes());
        // White to move: the first perspective is white's.
        rec[27] = 0;
        let bb = [0, 1].map(|p| hot::seen(&rec, p));
        // As `--ap-flat` counts them (allpairs.rs): the id without its class.
        let of = [0, 1].map(|p: usize| {
            let mut v = Vec::new();
            allpairs::each(&bb[p], |id| v.extend(ids.binary_search(&((id - id % 3) as u32)).ok().map(|i| i as u32)));
            v
        });
        for (got, want) in of.iter().zip(&part[1..]) {
            let mut got = got.clone();
            got.sort();
            let want: Vec<u32> = want.split_whitespace().map(|x| x.parse().unwrap()).collect();
            assert_eq!(got, want, "{}", part[0]);
            all += got.len();
        }
        n += 1;
    }
    println!("{n} positions, {all} rows: all the same");
}
