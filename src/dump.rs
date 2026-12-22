//! Diagnostic: 16 x i32 rows for every evaluation decision (RDDUMP=file).
use std::cell::RefCell; use std::io::Write;
thread_local! { static W: RefCell<Option<std::io::BufWriter<std::fs::File>>> = RefCell::new(std::env::var("RDDUMP").ok().map(|p| std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(p).unwrap()))); }
pub(crate) fn row(a: &[i32; 10], st: (u8, u8, u8, u8), b: &crate::Board) {
    W.with(|w| if let Some(w) = w.borrow_mut().as_mut() {
        let x = [st.0 as i32, st.1 as i32, st.2 as i32, st.3 as i32, b.bb.occ_all().count_ones() as i32, crate::color_index(b.side_to_move) as i32];
        for v in a.iter().chain(x.iter()) { w.write_all(&v.to_le_bytes()).unwrap(); }
    });
}
pub(crate) fn flush() { W.with(|w| if let Some(w) = w.borrow_mut().as_mut() { w.flush().unwrap(); }); }
