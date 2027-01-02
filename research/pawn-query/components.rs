thread_local! {
    static START:std::cell::Cell<[[u64;6];2]>=const {std::cell::Cell::new([[0;6];2])};
    static SUBSET: std::cell::Cell<u8> = const {std::cell::Cell::new(0)};
}
fn components() {
    use std::io::BufRead;
    let e = hugebox::HugeBox::new(EngineState::new());
    let mut b = Board::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        if line.starts_with("R\t") {
            b.set_fen(line.split('\t').nth(2).unwrap());
            START.set(b.bb.pieces);
        }
        if !line.starts_with("B\t") {
            continue;
        }
        let f: Vec<_> = line.splitn(8, '\t').collect();
        b.set_fen(f[6]);
        b.attach_nnue(e.active_net());
        let a: [i32; 12] = std::array::from_fn(|i| {
            SUBSET.set(i as u8);
            eval::nnue_for_side(&b, b.nnue.as_ref().unwrap())
        });
        assert_eq!(a[0], f[3].parse::<i32>().unwrap());
        assert_eq!(a[1], f[5].parse::<i32>().unwrap());
        println!("{}", a.map(|x| x.to_string()).join(" "));
    }
}
