#!/usr/bin/env python3
"""Study-only build of Rustduck: patch_engine.py SRCDIR. Never part of the engine.
- `evalfens FILE`: per FEN `<net's evaluation, side to move, cp> <in check> <good capture or promotion there>`.
- `evalfen FEN`: the first of these for one position; `eval`: for the position set before.
- environment RD_EXT_EVAL=<command>: every evaluation the search asks its net for comes instead from another program's
  own `eval` command (a black box behind a pipe), times RD_EXT_MUL. RD_EXT_KEY: start of the line that holds the number,
  RD_EXT_END: start of the last line of an answer. The search itself is untouched."""
import re, sys
d = sys.argv[1] + "/src/"
light = len(sys.argv) > 2  # any second word: only `evalfen`, for old versions that serve as evaluators


def sub(f, a, b, n=1):
    s = open(d + f).read()
    if s.count(a) < 1:
        sys.exit(f"{f}: no {a!r}")
    open(d + f, "w").write(s.replace(a, b, n))


if not light:
    sub("datagen.rs", "\nfn board_to_fen(", "\npub(crate) fn board_to_fen(")
    sub("search.rs", "\nfn see_ge(board", "\npub(crate) fn see_ge(board")
    sub("evalcache.rs", "        let eval = match &board.nnue {", """        if let Some(e) = crate::ext::eval(board) {
            *self.entries.at_mut(key) = Entry(Entry::tag(key) | e as i16 as u16 as u64);
            return e;
        }
        let eval = match &board.nnue {""")
s = open(d + "main.rs").read()
m = re.search(r"^mod \w+;", s, re.M)
s = s[:m.start()] + "mod ext;\n" + s[m.start():]
anchor = '        if cmd.starts_with("bench") {' if '        if cmd.starts_with("bench") {' in s else '        if cmd == "bench" {'
assert anchor in s
s = s.replace(anchor, '''        if cmd.starts_with("evalfen") || cmd == "eval" {
            ext::handle(cmd, &mut board, engine.active_net());
            continue;
        }
''' + anchor, 1)
open(d + "main.rs", "w").write(s)
EXT = (r'''//! Study only: see scripts/top/patch_engine.py.
use crate::Board;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Ext { _c: Child, w: ChildStdin, r: BufReader<ChildStdout>, key: String, end: String, mul: f64, line: String }
thread_local! { static EXT: std::cell::RefCell<Option<Option<Ext>>> = const { std::cell::RefCell::new(None) }; }

fn open() -> Option<Ext> {
    let cmd = std::env::var("RD_EXT_EVAL").ok()?;
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    let mut c = Command::new(cmd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("external evaluation");
    let mut w = c.stdin.take().unwrap();
    let mut r = BufReader::with_capacity(1 << 16, c.stdout.take().unwrap());
    w.write_all(b"uci\nisready\n").unwrap();
    let mut line = String::new();
    while !line.starts_with("readyok") {
        line.clear();
        assert!(r.read_line(&mut line).unwrap() > 0, "external evaluation ended");
    }
    Some(Ext { _c: c, w, r, key: var("RD_EXT_KEY"), end: var("RD_EXT_END"), mul: var("RD_EXT_MUL").parse().unwrap(), line })
}

pub(crate) fn eval(board: &Board) -> Option<i32> {
    EXT.with(|x| {
        let mut x = x.borrow_mut();
        let e = x.get_or_insert_with(open).as_mut()?;
        let fen = crate::datagen::board_to_fen(board);
        let mut f = fen.split(' ');
        let (a, b, c, d) = (f.next()?, f.next()?, f.next()?, f.next()?);
        e.w.write_all(format!("position fen {a} {b} {c} {d} 0 1\neval\n").as_bytes()).unwrap();
        let mut v = None;
        loop {
            e.line.clear();
            assert!(e.r.read_line(&mut e.line).unwrap() > 0, "external evaluation ended");
            if e.line.starts_with(e.key.as_str()) && v.is_none() {
                v = e.line[e.key.len()..].split_whitespace().find_map(|t| t.parse::<f64>().ok());
            }
            if e.line.starts_with(e.end.as_str()) { break; }
        }
        // No number: in check for that engine; then our own net answers.
        Some(((v? * e.mul).round() as i32).clamp(-20_000, 20_000))
    })
}

pub(crate) fn handle(cmd: &str, board: &mut Board, net: Option<std::sync::Arc<crate::nnue::Network>>) {
    if cmd == "eval" {
        board.attach_nnue(net);
        println!("eval {}", crate::eval::eval_for_side(board));
    } else if let Some(fen) = cmd.strip_prefix("evalfen ") {
        board.set_fen(fen);
        board.attach_nnue(net);
        println!("eval {}", crate::eval::eval_for_side(board));
    } else if let Some(path) = cmd.strip_prefix("evalfens ") {
        let text = std::fs::read_to_string(path.trim()).expect("positions");
        let mut moves = Vec::new();
        for line in text.lines() {
            board.set_fen(line);
            board.attach_nnue(net.clone());
            let ev = crate::eval::eval_for_side(board);
            let check = board.is_in_check(board.side_to_move);
            board.generate_legal_moves(true, &mut moves);
            let tactical = moves.iter().any(|&m| crate::search::see_ge(board, m, 0));
            println!("{} {} {}", ev, check as u8, tactical as u8);
        }
    }
    board.attach_nnue(None);
    crate::uci::flush_stdout();
}
''')
if light:
    EXT = """use crate::Board;
pub(crate) fn handle(cmd: &str, board: &mut Board, net: Option<std::sync::Arc<crate::nnue::Network>>) {
    if cmd == "eval" {
        board.attach_nnue(net);
        println!("eval {}", crate::eval::eval_for_side(board));
    } else if let Some(fen) = cmd.strip_prefix("evalfen ") {
        board.set_fen(fen);
        board.attach_nnue(net);
        println!("eval {}", crate::eval::eval_for_side(board));
    }
    board.attach_nnue(None);
    crate::uci::flush_stdout();
}
"""
open(d + "ext.rs", "w").write(EXT)
