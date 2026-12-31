"""actspatch.py SRC: adds `acts FILE` to a scratch copy of the engine: per position output bucket, static value, and the head's 1,024 input numbers (neuron order, side to move first) in hex."""
import sys
s = sys.argv[1] + '/src/'
def sub(f, a, b):
    t = open(s + f).read(); assert t.count(a) == 1, (f, a, t.count(a)); open(s + f, 'w').write(t.replace(a, b))
sub('rel.rs', "#[cfg(test)]\n/// Both perspectives' sums of a board, from nothing", "/// Both perspectives' sums of a board, from nothing")
sub('nnue.rs', "    #[cfg(test)]\n    pub(crate) fn refresh_with_relations", "    pub(crate) fn refresh_with_relations")
sub('nnue.rs', "    #[cfg(test)]\n    pub(crate) fn refresh(net: &Network", "    pub(crate) fn refresh(net: &Network")
sub('nnue_head.rs', "/// The original `finish` (tests).", '''pub(crate) fn plain_input(us: &[i16; H], them: &[i16; H]) -> Vec<u8> {
    [us, them].iter().flat_map(|a| (0..HALF).map(move |i| (((a[lane(i)] as i32).clamp(0, 255) * (a[lane(i + HALF)] as i32).clamp(0, 255) + 256) >> 9) as u8)).collect()
}

/// The original `finish` (tests).''')
sub('main.rs', '        if cmd.starts_with("evalhash") {', '''        if let Some(p) = cmd.strip_prefix("acts ") {
            let net = engine.active_net().unwrap();
            board.attach_nnue(Some(net.clone()));
            for l in std::fs::read_to_string(p.trim()).unwrap().lines() {
                board.set_fen(l);
                let a = net.refresh_with_relations(&board);
                let (u, t) = if board.side_to_move == Color::White { (0, 1) } else { (1, 0) };
                let x: String = nnue::head::plain_input(&a.v[u], &a.v[t]).iter().map(|b| format!("{b:02x}")).collect();
                println!("{} {} {}", nnue::bucket(board.bb.occ_all().count_ones()), eval::eval_for_side(&board), x);
            }
            continue;
        }
        if cmd.starts_with("evalhash") {''')
