thread_local! {
    static OBS: std::cell::RefCell<Vec<[[u64;6];2]>> = std::cell::RefCell::new(Vec::new());
}
fn trace_eval(b: &Board) {
    OBS.with(|o| o.borrow_mut().push(b.bb.pieces));
}
fn trace_roots() {
    use std::io::{BufRead, Write};
    let mut writer = std::io::BufWriter::new(std::fs::File::create("boards.bin").unwrap());
    let mut e = hugebox::HugeBox::new(EngineState::new());
    e.set_hash(16);
    let mut b = Board::new();
    for line in std::io::stdin().lock().lines() {
        let row = line.unwrap();
        let pos = row.split('|').nth(1).unwrap();
        e.clear_for_new_game();
        uci::handle_position(&format!("position {pos}"), &mut b, &mut e);
        OBS.with(|o| o.borrow_mut().clear());
        trace_eval(&b);
        search::handle_go("go nodes 25000", &mut b, &mut e);
        OBS.with(|o| {
            let v = o.borrow();
            writer.write_all(&(v.len() as u32).to_le_bytes()).unwrap();
            for bb in v.iter() {
                for x in bb.iter().flatten() {
                    writer.write_all(&x.to_le_bytes()).unwrap();
                }
            }
        });
    }
}
