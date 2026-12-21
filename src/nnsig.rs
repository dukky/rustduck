//! `nnsig <val.bin> <out.csv> [stride] [max]`: offline A2 diagnostics. For
//! packed 32-byte training records, log the NNUE's internal signals
//! (`nnue::nnsig`) next to the record's search score and the cheap features
//! of the 6 Nov uncertainty study (pieces, phase, material, en prise,
//! attacked). Not used by search.

use std::io::Write;

use crate::{movegen::piece_attacks, nnue, Board, Color, PieceType};

const VAL: [i32; 6] = [1, 3, 3, 5, 9, 100];

fn rec_fen(r: &[u8]) -> String {
    let occ0 = u64::from_le_bytes(r[..8].try_into().unwrap());
    let mut sq = [0xFFu8; 64];
    let (mut occ, mut n) = (occ0, 0);
    while occ != 0 {
        let s = occ.trailing_zeros() as usize;
        occ &= occ - 1;
        sq[s] = r[8 + n / 2] >> (4 * (n & 1)) & 0xF;
        n += 1;
    }
    let mut fen = String::new();
    for rank in (0..8).rev() {
        let mut empty = 0;
        for file in 0..8 {
            let p = sq[rank * 8 + file];
            if p == 0xFF {
                empty += 1;
                continue;
            }
            if empty > 0 {
                fen.push((b'0' + empty) as char);
                empty = 0;
            }
            let c = b"pnbrqk"[(p & 7) as usize] as char;
            fen.push(if p >> 3 == 1 { c } else { c.to_ascii_uppercase() });
        }
        if empty > 0 {
            fen.push((b'0' + empty) as char);
        }
        if rank > 0 {
            fen.push('/');
        }
    }
    fen.push_str(if r[27] == 1 { " b - - 0 1" } else { " w - - 0 1" });
    fen
}

fn kind_idx(k: PieceType) -> usize {
    match k {
        PieceType::Pawn => 0,
        PieceType::Knight => 1,
        PieceType::Bishop => 2,
        PieceType::Rook => 3,
        PieceType::Queen => 4,
        PieceType::King => 5,
    }
}

/// (pieces, phase, material stm POV, en prise stm, en prise opp, attacked stm, attacked opp).
fn cheap(board: &Board) -> [i32; 7] {
    let occ = board.bb.occ_all();
    let mut m = [[0i32; 64]; 2];
    for s in 0..64u8 {
        let Some(p) = board.squares[s as usize] else { continue };
        let v = VAL[kind_idx(p.kind)];
        let c = (p.color == Color::Black) as usize;
        let mut a = piece_attacks(s, p, occ);
        while a != 0 {
            let t = a.trailing_zeros() as usize;
            a &= a - 1;
            if m[c][t] == 0 || v < m[c][t] {
                m[c][t] = v;
            }
        }
    }
    let stm = (board.side_to_move == Color::Black) as usize;
    let mut f = [0i32; 7];
    for s in 0..64 {
        let Some(p) = board.squares[s] else { continue };
        let k = kind_idx(p.kind);
        let c = (p.color == Color::Black) as usize;
        f[0] += 1;
        f[1] += [0, 1, 1, 2, 4, 0][k];
        if k != 5 {
            f[2] += if c == stm { VAL[k] } else { -VAL[k] };
            let enemy = m[1 - c][s];
            if enemy != 0 {
                f[if c == stm { 5 } else { 6 }] += 1;
                if m[c][s] == 0 || enemy < VAL[k] {
                    f[if c == stm { 3 } else { 4 }] += 1;
                }
            }
        }
    }
    f
}

pub(crate) fn handle_nnsig(cmd: &str, net: Option<std::sync::Arc<nnue::Network>>) {
    let a: Vec<&str> = cmd.split_whitespace().collect();
    if a.len() < 3 {
        println!("usage: nnsig <in.bin> <out.csv> [stride] [max]");
        return;
    }
    let data = std::fs::read(a[1]).expect("read input");
    let stride: usize = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1);
    let max: usize = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
    let mut out = std::io::BufWriter::new(std::fs::File::create(a[2]).expect("create output"));
    writeln!(out, "idx,score,wdl,pieces,phase,material,enprise_us,enprise_them,attacked_us,attacked_them,{}", nnue::NNSIG_HEADER).unwrap();
    let mut board = Board::new();
    board.attach_nnue(net);
    let n = data.len() / 32;
    let mut done = 0;
    let mut i = 0;
    while i < n && done < max {
        let r = &data[i * 32..i * 32 + 32];
        board.set_fen(&rec_fen(r));
        let mut sc = i16::from_le_bytes([r[24], r[25]]) as i32;
        let mut wdl = r[26] as i32;
        if r[27] == 1 {
            sc = -sc;
            wdl = 2 - wdl;
        }
        let f = cheap(&board);
        if let Some(s) = nnue::nnsig(&board) {
            writeln!(out, "{i},{sc},{wdl},{},{},{},{},{},{},{},{s}", f[0], f[1], f[2], f[3], f[4], f[5], f[6]).unwrap();
        }
        done += 1;
        i += stride;
    }
    out.flush().unwrap();
    println!("nnsig: {done} positions -> {}", a[2]);
}
