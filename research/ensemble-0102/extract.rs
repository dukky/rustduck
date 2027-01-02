#[test]
fn ensemble_extract() {
    use crate::PieceType::*;
    use std::io::Write;
    let net = Network::embedded_as_file();
    let h = net.head.as_ref().unwrap();
    let mut w = std::io::BufWriter::new(std::fs::File::create("../params").unwrap());
    for b in 0..8 {
        let stride = h.words().len() / 8;
        for &p in &h.words()[b * stride + 16 * 1024 + 16..(b + 1) * stride] {
            w.write_all(&(p as f32 / 8192.).to_le_bytes()).unwrap();
        }
        w.write_all(&(net.out_b[b] as f32 / (QA as f32 * QB as f32)).to_le_bytes())
            .unwrap();
    }
    drop(w);
    let mut board = Board::new();
    board.hce_live = false;
    for name in ["train", "g19", "march"] {
        let data = std::fs::read(format!("../{name}.bin")).unwrap();
        let mut w = std::io::BufWriter::new(std::fs::File::create(format!("../{name}.z")).unwrap());
        for r in data.chunks_exact(32).take(1048576) {
            let mut occ = u64::from_le_bytes(r[..8].try_into().unwrap());
            let n = occ.count_ones();
            let b = bucket(n);
            let us = r[27] as usize;
            board.side_to_move = [Color::White, Color::Black][us];
            board.squares.fill(None);
            board.bb = Default::default();
            board.white_king_sq = None;
            board.black_king_sq = None;
            for j in 0..n as usize {
                let sq = occ.trailing_zeros() as u8;
                occ &= occ - 1;
                let nib = (r[8 + j / 2] >> (4 * (j % 2))) & 15;
                let kind = [Pawn, Knight, Bishop, Rook, Queen, King][(nib & 7) as usize];
                let color = if nib < 8 { Color::White } else { Color::Black };
                if kind == King {
                    if nib < 8 {
                        board.white_king_sq = Some(sq)
                    } else {
                        board.black_king_sq = Some(sq)
                    }
                }
                let pc = Piece { kind, color };
                board.squares[sq as usize] = Some(pc);
                board.acc_add(sq, pc);
            }
            let a = net.refresh_with_relations(&board);
            let (z, out) = h.expose(b, &a.v[us], &a.v[1 - us]);
            let score = i16::from_le_bytes([r[24], r[25]]) as f32;
            let v = 0.5 * (r[26] as f32 / 2. + 1. / (1. + (-score / 400.).exp()));
            let target = if us == 0 { v } else { 1. - v };
            for x in z.into_iter().chain([b as f32, target, out]) {
                w.write_all(&x.to_le_bytes()).unwrap();
            }
        }
        println!("extracted {name}");
    }
}
