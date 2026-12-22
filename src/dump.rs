//! Diagnostic: 20 x i32 rows for every evaluation decision (RDDUMP=file).
use std::cell::RefCell; use std::io::Write;
thread_local! { static W: RefCell<Option<std::io::BufWriter<std::fs::File>>> = RefCell::new(std::env::var("RDDUMP").ok().map(|p| std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(p).unwrap()))); }
pub(crate) fn row(a: &[i32; 10], st: (u8, u8, u8, u8), b: &crate::Board) {
    W.with(|w| if let Some(w) = w.borrow_mut().as_mut() {
        let x = [st.0 as i32, st.1 as i32, st.2 as i32, st.3 as i32, b.bb.occ_all().count_ones() as i32, crate::color_index(b.side_to_move) as i32];
        // The move's surroundings, from the child's board: (attacked by, attacked by a lesser
        // piece of) the child's side and defended at `to`; the same for `from`; the best enemy
        // piece the moved one now attacks; pawn-structure slot.
        let (from, to) = (st.2, st.3);
        let stm = b.side_to_move;
        let m = crate::movegen::threat_maps(b, stm);
        let own = crate::movegen::threat_maps(b, stm.opposite());
        let bit = |x: u64, q: u8| ((x >> q) & 1) as i32;
        let mut y = [0i32; 4];
        if let (Some(pc), true) = (b.squares[to as usize], st.0 != 15) {
            y[0] = bit(m.all, to) + 2 * bit(m.by_lesser(pc.kind), to) + 4 * bit(own.all, to);
            y[1] = bit(m.all, from) + 2 * bit(m.by_lesser(pc.kind), from);
            let at = crate::movegen::piece_attacks(to, pc, b.bb.occ_all());
            let them = &b.bb.pieces[crate::color_index(stm)];
            for k in 0..5 {
                if at & them[k] != 0 {
                    let loose = at & them[k] & !m.all != 0;
                    if k > pc.kind as usize || loose { y[2] = 1 + k as i32 + if loose { 5 } else { 0 }; }
                }
            }
            y[3] = (b.bb.pieces[0][0] ^ b.bb.pieces[1][0].rotate_left(23)).wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_shr(54) as i32;
        }
        for v in a.iter().chain(x.iter()).chain(y.iter()) { w.write_all(&v.to_le_bytes()).unwrap(); }
    });
}
pub(crate) fn flush() { W.with(|w| if let Some(w) = w.borrow_mut().as_mut() { w.flush().unwrap(); }); }
