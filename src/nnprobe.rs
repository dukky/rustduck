//! `nnprobe <records.bin> <out.tsv> <stride> <offset> <nodes> <threads>`:
//! offline study of NNUE forward-pass signals vs static-eval error. For every
//! `stride`-th 32-byte trainer record (from `offset`), writes the net's
//! forward-pass diagnostics, cheap board features and a fresh fixed-node
//! search score (net cp, side to move POV). Not used by play.

use super::*;
use crate::movegen::threat_maps;
use crate::search::{LAST_SEARCH_DEPTH, LAST_SEARCH_SCORE, QUIET_SEARCH};
use std::io::Write as _;

const VAL: [i32; 6] = [1, 3, 3, 5, 9, 0];

fn rec_to_fen(r: &[u8]) -> (String, i32, u8) {
    let occ = u64::from_le_bytes(r[..8].try_into().unwrap());
    let mut sq = [0xFFu8; 64];
    let mut n = 0;
    let mut o = occ;
    while o != 0 {
        let s = o.trailing_zeros() as usize;
        sq[s] = (r[8 + n / 2] >> (4 * (n & 1))) & 0xF;
        n += 1;
        o &= o - 1;
    }
    let mut fen = String::new();
    for rank in (0..8).rev() {
        let mut e = 0;
        for file in 0..8 {
            let p = sq[rank * 8 + file];
            if p == 0xFF {
                e += 1;
                continue;
            }
            if e > 0 {
                fen.push((b'0' + e) as char);
                e = 0;
            }
            let c = b"pnbrqk"[(p & 7) as usize] as char;
            fen.push(if p & 8 != 0 { c } else { c.to_ascii_uppercase() });
        }
        if e > 0 {
            fen.push((b'0' + e) as char);
        }
        if rank > 0 {
            fen.push('/');
        }
    }
    let stm = r[27];
    fen.push_str(if stm == 0 { " w - - 0 1" } else { " b - - 0 1" });
    let score = i16::from_le_bytes([r[24], r[25]]) as i32;
    (fen, score, r[26])
}

/// Pieces of `side` (not kings) attacked by the enemy and either
/// undefended or attacked by a cheaper piece: (count, largest value).
fn hanging(board: &Board, side: Color) -> (u32, i32) {
    let enemy = threat_maps(board, side.opposite());
    let own = threat_maps(board, side);
    let c = color_index(side);
    let (mut n, mut mx) = (0, 0);
    for (k, kind) in [PieceType::Pawn, PieceType::Knight, PieceType::Bishop, PieceType::Rook, PieceType::Queen].iter().enumerate() {
        let bb = board.bb.pieces[c][k] & enemy.all & (!own.all | enemy.by_lesser(*kind));
        n += bb.count_ones();
        if bb != 0 {
            mx = mx.max(VAL[k]);
        }
    }
    (n, mx)
}

pub(crate) fn handle_nnprobe(cmd: &str) {
    let a: Vec<&str> = cmd.split_whitespace().collect();
    if a.len() < 7 {
        eprintln!("usage: nnprobe <records.bin> <out.tsv> <stride> <offset> <nodes> <threads>");
        return;
    }
    let data = std::fs::read(a[1]).expect("read records");
    let stride: usize = a[3].parse().unwrap();
    let offset: usize = a[4].parse().unwrap();
    let nodes: u64 = a[5].parse().unwrap();
    let threads: usize = a[6].parse().unwrap();
    let nrec = data.len() / 32;
    let idx: Vec<usize> = (offset..nrec).step_by(stride).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut f = std::fs::File::create(a[2]).expect("create out");
    writeln!(f, "idx\tpieces\teval\tsearch\tdepth\trec\tres\tlin\tlin_us\tlin_them\thead\teval_lo\teval_hi\tacc_zero\tacc_sat\tnnz_us\tnnz_them\txsum\tl1_dead\tl1_lin\tl1_sat\tl1_margin\tl2_dead\tl2_lin\tl2_sat\tl3_pos\tl3_neg\tgrad2\thce\tmat\tnpm_diff\tnpm_tot\thang_us\thangmax_us\thang_them\thangmax_them\tnlegal\tsens").unwrap();
    let out = std::sync::Mutex::new((f, 0usize));
    std::thread::scope(|s| {
        for _ in 0..threads {
            std::thread::Builder::new().stack_size(256 << 20).spawn_scoped(s, || {
                QUIET_SEARCH.with(|q| q.set(true));
                let mut engine = EngineState::new();
                engine.set_hash(16);
                engine.own_book = false;
                engine.threads = 1;
                let net = engine.nnue_net.clone().expect("net");
                let mut board = Board::new();
                let mut moves = Vec::new();
                let go = format!("go nodes {}", nodes);
                loop {
                    let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if j >= idx.len() {
                        break;
                    }
                    let i = idx[j];
                    let (fen, rec_score, result) = rec_to_fen(&data[i * 32..i * 32 + 32]);
                    board.set_fen(&fen);
                    let stm = board.side_to_move;
                    let white = stm == Color::White;
                    board.generate_legal_moves(false, &mut moves);
                    if moves.is_empty() {
                        continue;
                    }
                    let nlegal = moves.len();
                    let d = nnue::diag(&net, &board);
                    let hce = eval::hce_for_side(&board);
                    let mut mat = [0i32; 2];
                    let mut npm = [0i32; 2];
                    for c in 0..2 {
                        for k in 0..5 {
                            let v = board.bb.pieces[c][k].count_ones() as i32 * VAL[k];
                            mat[c] += v;
                            if k > 0 {
                                npm[c] += v;
                            }
                        }
                    }
                    let (us_i, them_i) = if white { (0, 1) } else { (1, 0) };
                    let (h_us, hmax_us) = hanging(&board, stm);
                    let (h_them, hmax_them) = hanging(&board, stm.opposite());
                    let pieces = board.bb.occ_all().count_ones();

                    engine.clear_for_new_game();
                    engine.position_history.push(board_hash(&board, &engine.zobrist));
                    let (sc, depth) = if nodes > 0 {
                        let _ = search::handle_go(&go, &mut board, &mut engine);
                        (LAST_SEARCH_SCORE.with(|s| s.get()), LAST_SEARCH_DEPTH.with(|s| s.get()))
                    } else {
                        (0, 0)
                    };
                    if sc.abs() >= MATE_SCORE - 1000 {
                        continue;
                    }
                    let search_cp = sc * eval::NNUE_EVAL_DIV;
                    let rec_stm = if white { rec_score } else { -rec_score };
                    let res_stm = if white { result as i32 - 1 } else { 1 - result as i32 };
                    let h = &d.head;
                    let line = format!(
                        "{i}\t{pieces}\t{eval}\t{search_cp}\t{depth}\t{rec_stm}\t{res_stm}\t{lin:.1}\t{linu:.1}\t{lint:.1}\t{head:.1}\t{elo}\t{ehi}\t{az}\t{asat}\t{nu}\t{nt}\t{xs}\t{l1d}\t{l1l}\t{l1s}\t{l1m:.3}\t{l2d}\t{l2l}\t{l2s}\t{l3p:.1}\t{l3n:.1}\t{g2:.3}\t{hce}\t{mat}\t{npmd}\t{npmt}\t{hu}\t{hmu}\t{ht}\t{hmt}\t{nlegal}\t{sens:.4}\n",
                        eval = d.eval,
                        lin = d.lin_cp,
                        linu = d.lin_us_cp,
                        lint = d.lin_them_cp,
                        head = d.head_cp,
                        elo = d.eval_lo.map_or("NA".into(), |v| v.to_string()),
                        ehi = d.eval_hi.map_or("NA".into(), |v| v.to_string()),
                        az = d.acc_zero[us_i] + d.acc_zero[them_i],
                        asat = d.acc_sat[us_i] + d.acc_sat[them_i],
                        nu = h.nnz_us,
                        nt = h.nnz_them,
                        xs = h.xsum,
                        l1d = h.l1_dead,
                        l1l = h.l1_lin,
                        l1s = h.l1_sat,
                        l1m = h.l1_margin,
                        l2d = h.l2_dead,
                        l2l = h.l2_lin,
                        l2s = h.l2_sat,
                        l3p = h.l3_pos as f64 * 400.0,
                        l3n = h.l3_neg as f64 * 400.0,
                        g2 = h.grad2,
                        hce = hce,
                        mat = mat[us_i] - mat[them_i],
                        npmd = npm[us_i] - npm[them_i],
                        npmt = npm[0] + npm[1],
                        hu = h_us,
                        hmu = hmax_us,
                        ht = h_them,
                        hmt = hmax_them,
                        sens = d.sens,
                    );
                    let mut o = out.lock().unwrap();
                    o.0.write_all(line.as_bytes()).unwrap();
                    o.1 += 1;
                    if o.1 % 1000 == 0 {
                        eprintln!("nnprobe: {} / {}", o.1, idx.len());
                    }
                }
            }).unwrap();
        }
    });
    eprintln!("nnprobe: done");
}
