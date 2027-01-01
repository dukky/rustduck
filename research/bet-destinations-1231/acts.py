"""acts.py ENGINE_DIR: adds the command `acts FENS OUT`: OUT.head, the words of the small layers as the engine holds them; OUT.act, for each position a byte (bucket), a u16 (how many) and (u16 place, u8 value) of what enters them; and
prints the engine's value for each (`V n`)."""
import sys
R = sys.argv[1]; p = R + '/src/main.rs'; t = open(p).read(); i = t.index('        if cmd.starts_with("selftest") {')
t = t[:i] + '''        if let Some(f) = cmd.strip_prefix("acts ") { let (a, b) = f.trim().split_once(' ').unwrap(); nnue::acts(a, b, &mut board, &mut engine); continue; }
''' + t[i:]; open(p, 'w').write(t)
import os
OLD = not os.path.exists(R + '/src/rel.rs')  # a net without relations (6294d947)
p = R + '/src/rel.rs'; t = '' if OLD else open(p).read(); k = "#[cfg(test)]\n/// Both perspectives' sums of a board, from nothing"
if not OLD: assert t.count(k) == 1; open(p, 'w').write(t.replace(k, k[13:]))
p = R + '/src/nnue.rs'; t = open(p).read()
for k in ('    #[cfg(test)]\n    pub(crate) fn refresh_with_relations', '    #[cfg(test)]\n    pub(crate) fn refresh(net')[OLD:]: assert t.count(k) == 1, k; t = t.replace(k, k.replace('    #[cfg(test)]\n', '', 1))
t += '''
pub(crate) fn acts(path: &str, to: &str, board: &mut Board, engine: &mut crate::EngineState) {
    use std::io::Write;
    let text = std::fs::read_to_string(path).unwrap(); let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(format!("{to}.act")).unwrap()); let mut say = std::io::BufWriter::new(std::io::stdout());
    let mut first = true;
    for l in text.lines() {
        crate::uci::handle_position(&format!("position fen {l}"), board, engine); let net = engine.active_net().unwrap(); board.attach_nnue(Some(net.clone()));
        if first { first = false; std::fs::write(format!("{to}.head"), net.head.as_ref().unwrap().words().iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>()).unwrap() }
        let acc = net.refresh_with_relations(board); let us = board.side_to_move as usize; let n = board.bb.occ_all().count_ones() as usize;
        let mut e: Vec<u8> = vec![]; let mut c = 0u16;
        for (s, a) in [&acc.v[us], &acc.v[us ^ 1]].into_iter().enumerate() { for i in 0..H / 2 { let q = |j: usize| a[head::lane(j)].clamp(0, 255) as u32; let x = (q(i) * q(i + H / 2) + 256) >> 9; if x > 0 { c += 1; e.extend(((s * H / 2 + i) as u16).to_le_bytes()); e.push(x as u8) } } }
        out.write_all(&[((n - 2) * 8 / 32) as u8]).unwrap(); out.write_all(&c.to_le_bytes()).unwrap(); out.write_all(&e).unwrap();
        let key = crate::tt::board_hash(board, &engine.zobrist); let _ = writeln!(say, "V {}", engine.eval_cache.eval(board, key));
    }
}
'''
open(p, 'w').write(t.replace('net.refresh_with_relations(board)', 'Accumulator::refresh(&net, board)') if OLD else t)
