//! FEN lines in, one line out: `uci:permille ...` for the legal moves, best first.
use gumbel_search::mcnet::McNet;
use std::io::{BufRead, Write};
fn main() {
    let net = McNet::load(std::env::args().nth(1).unwrap()).unwrap();
    let out = std::io::stdout();
    for l in std::io::stdin().lock().lines() {
        let l = l.unwrap();
        let p = chesscore_nnue::Position::from_fen_plain(l.trim()).unwrap();
        let m = p.legal_moves();
        let g = net.policy(&p, &m);
        let mx = g.iter().cloned().fold(f32::MIN, f32::max);
        let e: Vec<f32> = g.iter().map(|x| (x - mx).exp()).collect();
        let s: f32 = e.iter().sum();
        let mut v: Vec<(f32, String)> = m.iter().zip(&e).map(|(m, x)| (x / s, chesscore_nnue::Position::uci(*m))).collect();
        v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let mut o = out.lock();
        writeln!(o, "{}", v.iter().map(|(p, u)| format!("{}:{}", u, (p * 1000.0) as u32)).collect::<Vec<_>>().join(" ")).unwrap();
        o.flush().unwrap();
    }
}
