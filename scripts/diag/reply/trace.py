"""Instrument the scratch copy only, after the uninstrumented probe."""
from pathlib import Path

src = Path('src/search.rs')
s = src.read_text()
assert 'include!("../probe.rs");' in s and 'TRIED' not in s
edits = 0
for start in ['fn negamax_body(', 'fn quiescence(']:
    i = s.index(start)
    j = s.index('\n}', i)
    body = s[i:j]
    marker = 'let undo = board.make_move(mv);'
    edits += body.count(marker)
    s = s[:i] + body.replace(marker, 'if ply == 0 { TRIED.with(|v| v.borrow_mut().push(mv)); }\n        '+marker) + s[j:]
assert edits == 3
s += 'thread_local! { static TRIED: std::cell::RefCell<Vec<Move>> = std::cell::RefCell::new(Vec::new()); }\n'
probe = Path('probe.rs')
p = probe.read_text()
marker = 'print!(" {} {}", -v, s.nodes);'
assert p.count(marker) == 1
p = p.replace(marker, marker + '''
                TRIED.with(|v| {
                    let moves = v.borrow_mut().drain(..).map(move_to_uci).collect::<Vec<_>>();
                    eprintln!("tried {} {} {depth} {}",f[0],move_to_uci(m),moves.join(" "));
                });''')
src.write_text(s)
probe.write_text(p)
