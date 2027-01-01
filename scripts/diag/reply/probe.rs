// Diagnostic only. Included in the search module of an isolated copy.
pub(crate) fn reply_probe() {
    use crate::bitboard::{bishop_attacks, knight_attacks, rook_attacks};
    use crate::movegen::{move_to_uci, CheckInfo};
    use std::hint::black_box;
    use std::io::BufRead;

    fn quiet(b: &Board, m: Move) -> bool {
        b.squares[m.to() as usize].is_none() && !m.is_en_passant() && m.promotion().is_none()
    }
    // Control of empty checking squares by N/B/R/Q under a virtual quiet move.
    // Intentionally ignores pins, discovered checks, pawns and the rook in castling.
    #[inline(never)]
    fn direct(b: &Board, m: Move) -> u64 {
        let from = m.from() as usize;
        let to = m.to() as usize;
        let king = b.king_square(b.side_to_move).unwrap() as usize;
        let k = if from == king { to } else { king };
        let occ = (b.bb.occ_all() ^ (1 << from)) | (1 << to);
        let p = &b.bb.pieces[color_index(b.side_to_move.opposite())];
        let mut result = 0;
        for i in 1..=4 {
            let mut men = p[i];
            while men != 0 {
                let s = men.trailing_zeros() as usize;
                men &= men - 1;
                result |= match i {
                    1 => knight_attacks(s) & knight_attacks(k),
                    2 => bishop_attacks(s, occ) & bishop_attacks(k, occ),
                    3 => rook_attacks(s, occ) & rook_attacks(k, occ),
                    _ => {
                        (rook_attacks(s, occ) | bishop_attacks(s, occ))
                            & (rook_attacks(k, occ) | bishop_attacks(k, occ))
                    }
                };
            }
        }
        result & !occ
    }
    let mut e = crate::hugebox::HugeBox::new(EngineState::new());
    e.set_hash(1);
    let mut b = Board::new();
    let mut moves = Vec::with_capacity(256);
    let mut replies = Vec::with_capacity(256);
    let mut roots = Vec::new();
    let mut spent = [0u128; 6];
    let mut nodes = [0u64; 6];
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let f: Vec<_> = line.split('|').collect();
        b.attach_nnue(None);
        crate::uci::handle_position(&format!("position {}", f[1]), &mut b, &mut e);
        if b.is_in_check(b.side_to_move) {
            continue;
        }
        b.generate_legal_moves(false, &mut moves);
        assert_eq!(moves.len(), f[2].split_whitespace().count());
        let info = CheckInfo::new(&b);
        let mut shortlist = Vec::new();
        for v in f[2].split_whitespace() {
            let a: Vec<_> = v.split(':').collect();
            let m = *moves.iter().find(|&&m| move_to_uci(m) == a[0]).unwrap();
            if quiet(&b, m) && !info.gives_check(&b, m) {
                shortlist.push((a[1].parse::<i32>().unwrap(), m, a[2]));
            }
        }
        if shortlist.len() < 4 {
            continue;
        }
        shortlist.sort_by_key(|x| std::cmp::Reverse(x.0));
        let pair = [shortlist[0].1, shortlist[1].1];
        roots.push((b.clone(), pair));
        b.attach_nnue(e.active_net());
        for &(q, m, y) in &shortlist[..2] {
            let fast = direct(&b, m);
            let u = b.make_move(m);
            b.generate_legal_moves(false, &mut replies);
            let ci = CheckInfo::new(&b);
            let mut checks = 0u64;
            let mut targets = 0u64;
            let mut noisy = 0;
            let mut landing = 0;
            let mut safe = 0u64;
            for &r in &replies {
                if !quiet(&b, r) {
                    noisy += 1;
                    if r.to() == m.to() {
                        landing += 1;
                    }
                } else if ci.gives_check(&b, r) {
                    let bit = 1u64 << r.to();
                    checks |= bit;
                    let u2 = b.make_move(r);
                    if !crate::movegen::is_square_attacked(&b, r.to(), b.side_to_move) {
                        safe |= bit
                    }
                    b.undo_move(r, u2);
                }
                targets |= 1u64 << r.to();
            }
            let key = board_hash(&b, &e.zobrist);
            print!(
                "{} {} {q} {y} {fast} {checks} {safe} {targets} {noisy} {landing}",
                f[0],
                move_to_uci(m)
            );
            for depth in [0, 1, 2, 3, 5] {
                e.clear_for_new_game();
                let mut s = Search::new(None);
                let mut rep = vec![key];
                let t = Instant::now();
                let v = if depth == 0 {
                    quiescence(
                        &mut b, -INF, INF, &mut s, &mut e, &mut rep, key, 0, None, None,
                    )
                } else {
                    negamax(
                        &mut b, depth, -INF, INF, 0, &mut s, &mut e, &mut rep, key, None, true,
                        None, false,
                    )
                };
                spent[depth as usize] += t.elapsed().as_nanos();
                nodes[depth as usize] += s.nodes;
                print!(" {} {}", -v, s.nodes);
            }
            println!();
            b.undo_move(m, u);
        }
    }
    eprintln!("nodes {:?} ns {:?}", nodes, spent);
    // Seeded placeholder 64-channel offer and veto tables, indexed by from/to and checking square respectively.
    let mut seed = 91u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        seed
    };
    let offers: [u64; 4096] = std::array::from_fn(|_| random() & random() & random());
    let veto: [u64; 64] = std::array::from_fn(|_| random());
    let pooled = |board: &Board, m: Move| {
        let mut mask = direct(board, m);
        let mut survives = offers[m.from() as usize * 64 + m.to() as usize];
        while mask != 0 {
            survives &= !veto[mask.trailing_zeros() as usize];
            mask &= mask - 1;
        }
        survives
    };
    // Reuse preallocated buffers. Time the graph alone, with no NNUE state.
    for pass in 0..10 {
        for mode in [0, 1, 2, 3, 4, 5, 6].map(|i| (i + pass) % 7) {
            let t = Instant::now();
            let mut terms = 0usize;
            for _ in 0..12 {
                for (board, pair) in &mut roots {
                    let board = black_box(board);
                    match mode {
                        0 => {
                            for &m in pair.iter() {
                                black_box(direct(board, m));
                                terms += 1;
                            }
                        }
                        1 => {
                            board.generate_legal_moves(false, &mut moves);
                            terms += black_box(&moves).len();
                        }
                        2 => {
                            board.generate_legal_moves(false, &mut moves);
                            for &m in &moves {
                                let u = board.make_move(m);
                                board.generate_legal_moves(false, &mut replies);
                                terms += black_box(&replies).len();
                                board.undo_move(m, u);
                            }
                        }
                        3 => {
                            board.generate_legal_moves(false, &mut moves);
                            for &m in &moves {
                                if quiet(board, m) {
                                    black_box(direct(board, m));
                                    terms += 1;
                                }
                            }
                        }
                        5 => {
                            black_box(pooled(board, pair[0]) | pooled(board, pair[1]));
                            terms += 2;
                        }
                        6 => {
                            board.generate_legal_moves(false, &mut moves);
                            let mut bits = 0;
                            for &m in &moves {
                                if quiet(board, m) {
                                    bits |= pooled(board, m);
                                    terms += 1;
                                }
                            }
                            black_box(bits);
                        }
                        _ => {
                            for &m in pair.iter() {
                                let u = board.make_move(m);
                                board.generate_legal_moves(false, &mut replies);
                                let ci = CheckInfo::new(board);
                                let mut mask = 0u64;
                                for &r in &replies {
                                    if quiet(board, r) && ci.gives_check(board, r) {
                                        mask |= 1 << r.to();
                                    }
                                }
                                black_box(mask);
                                terms += 1;
                                board.undo_move(m, u);
                            }
                        }
                    }
                }
            }
            eprintln!(
                "bench {pass} {mode} {} {terms} {}",
                roots.len() * 12,
                t.elapsed().as_nanos()
            );
        }
    }
}
