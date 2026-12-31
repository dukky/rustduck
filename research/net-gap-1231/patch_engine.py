#!/usr/bin/env python3
"""Study-only build of Rustduck: patch_engine.py SRCDIR (grown from scripts/top/patch_engine.py on learn-1228). Never part of the engine.
- `evalfens FILE`: per FEN `<net's evaluation, side to move, cp> <in check> <good capture or promotion there>`; `evalfen FEN`, `eval`: one position.
- RD_EXT_EVAL=<command>: another program's own `eval` command (a black box behind a pipe) gives the values, times RD_EXT_MUL.
  RD_EXT_KEY: start of the line that holds the number, RD_EXT_END: start of the last line of an answer, RD_EXT_VIEW=w: the number is White's view.
- RD_EXT_MODE: all (default) | in:<class> | not:<class> (theirs only there, ours elsewhere) | self (ours times RD_EXT_MUL, no pipe) | nil (everything runs, ours is used)
  classes: see fn class in ext.rs below; rnd:P:K = P% of the bands of K men, drawn anew for every game: a control that lasts down a line as a class does
  | level (ours, shifted by the mean of theirs less ours over the root and its replies) | rank (theirs, shifted back by it)."""
import re, sys
d = sys.argv[1] + "/src/"


def sub(f, a, b, n=1):
    s = open(d + f).read()
    if s.count(a) != n:
        sys.exit(f"{f}: {s.count(a)} times {a!r}")
    open(d + f, "w").write(s.replace(a, b))


sub("datagen.rs", "\nfn board_to_fen(", "\npub(crate) fn board_to_fen(")
sub("search.rs", "\nfn see_ge(board", "\npub(crate) fn see_ge(board")
sub("evalcache.rs", "            Some(st) => nnue_for_side(board, st),", "            Some(st) => crate::ext::eval(board, nnue_for_side(board, st)),")
sub("search.rs", "    raw * (p.rule50_div - clock) / p.rule50_div", "    (raw + crate::ext::shift(board)) * (p.rule50_div - clock) / p.rule50_div")
sub("search.rs", "-engine.eval_cache.eval(board, child_key) >", "-(engine.eval_cache.eval(board, child_key) + crate::ext::shift(board)) >")
sub("nnue.rs", "    top: usize,\n    /// Finny", "    pub(crate) top: usize,\n    /// Finny")
sub("main.rs", "            let best = handle_go(cmd, &mut board, &mut engine);", "            ext::root(&board, engine.active_net());\n            let best = handle_go(cmd, &mut board, &mut engine);")
s = open(d + "main.rs").read()
m = re.search(r"^mod \w+;", s, re.M)
s = s[:m.start()] + "mod ext;\n" + s[m.start():]
anchor = '        if cmd.starts_with("bench") {'
assert s.count(anchor) == 1
s = s.replace(anchor, '''        if cmd.starts_with("evalfen") || cmd == "eval" || cmd == "extlog" {
            ext::handle(cmd, &mut board, engine.active_net());
            continue;
        }
''' + anchor, 1)
a = '        if cmd.starts_with("position") {\n'
assert s.count(a) == 1
s = s.replace(a, a + "            ext::game(cmd);\n")
open(d + "main.rs", "w").write(s)
EXT = r'''//! Study only: see research/net-gap-1231/patch_engine.py.
use crate::{Board, Color};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Ext { _c: Child, w: ChildStdin, r: BufReader<ChildStdout>, key: String, end: String, white: bool, line: String }
#[derive(Clone, PartialEq)]
enum Mode { Off, All, Own, Nil, Level, Rank, In(String), Not(String) }
/// With RD_EXT_LOG=1: nodes with a value, those that take theirs, those whose parent has a value too, and of these the ones where the two take different scorers.
struct State { mode: Mode, mul: f64, ext: Option<Ext>, shift: i32, log: Option<([u64; 4], Vec<Option<bool>>)> }
thread_local! { static GAME: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }

fn hash(s: &[u8], h: u64) -> u64 {
    let mut h = s.iter().fold(h ^ 0xcbf29ce484222325, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    h = (h ^ (h >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94d049bb133111eb);
    h ^ (h >> 31)
}

/// The opening a `position` command starts from names the game.
pub(crate) fn game(cmd: &str) { GAME.with(|g| g.set(hash(cmd.split(" moves").next().unwrap().trim().as_bytes(), 0))); }
thread_local! { static ST: std::cell::RefCell<Option<State>> = const { std::cell::RefCell::new(None) }; }

fn open() -> State {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    let m = var("RD_EXT_MODE");
    let cmd = var("RD_EXT_EVAL");
    let mode = match m.as_str() {
        "self" => Mode::Own,
        _ if cmd.is_empty() => Mode::Off,
        "" | "all" => Mode::All,
        "nil" => Mode::Nil,
        "level" => Mode::Level,
        "rank" => Mode::Rank,
        x if x.starts_with("in:") => Mode::In(x[3..].into()),
        x if x.starts_with("not:") => Mode::Not(x[4..].into()),
        x => panic!("mode {x}"),
    };
    let log = (!var("RD_EXT_LOG").is_empty()).then(|| ([0; 4], vec![None; 512]));
    let mul = var("RD_EXT_MUL").parse().unwrap_or(1.0);
    if cmd.is_empty() { return State { mode, mul, ext: None, shift: 0, log }; }
    let mut c = Command::new(cmd).env_remove("RD_EXT_EVAL").env_remove("RD_EXT_MODE").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("external evaluation");
    let mut w = c.stdin.take().unwrap();
    let mut r = BufReader::with_capacity(1 << 16, c.stdout.take().unwrap());
    w.write_all(b"uci\nsetoption name Hash value 1\nisready\n").unwrap();
    let mut line = String::new();
    w.write_all(b"position startpos\nisready\ngo depth 1\n").unwrap(); // a search last: whatever was still to be printed is out before its answer
    while !line.starts_with("bestmove") {
        line.clear();
        assert!(r.read_line(&mut line).unwrap() > 0, "external evaluation ended");
    }
    State { mode, mul, ext: Some(Ext { _c: c, w, r, key: var("RD_EXT_KEY"), end: var("RD_EXT_END"), white: var("RD_EXT_VIEW") == "w", line }), shift: 0, log }
}

/// Their value for the side to move in our units; None: no number (in check for that engine).
fn theirs(e: &mut Ext, mul: f64, fen: &str) -> Option<i32> {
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
    let v = if e.white && b == "b" { -v? } else { v? };
    Some(((v * mul).round() as i32).clamp(-20_000, 20_000))
}

/// Kinds of positions, read off the FEN and our own value.
fn class(name: &str, board: &Board, fen: &str, own: i32) -> bool {
    let men = fen.split(' ').next().unwrap();
    let n = |c: char| men.matches(c).count() as i32;
    let both = |c: char| n(c) + n(c.to_ascii_uppercase());
    let phase = both('n') + both('b') + 2 * both('r') + 4 * both('q');
    let side = |up: bool| "pnbrq".chars().zip([1, 3, 3, 5, 9]).map(|(c, w)| w * n(if up { c.to_ascii_uppercase() } else { c })).sum::<i32>();
    match name {
        "open" => phase >= 18,
        "mid" => (8..18).contains(&phase),
        "end" => phase < 8,
        "queens" => both('q') > 0,
        "bothq" => n('q') > 0 && n('Q') > 0,
        "level" => side(true) == side(false),
        "uneven" => (side(true) - side(false)).abs() >= 2,
        "close" => own.abs() < 100,
        "decided" => own.abs() >= 250,
        // Half of all positions, by a hash of the placement: what switching between two scorers costs by itself.
        "half" => fen.bytes().take_while(|&b| b != b' ').fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)).count_ones() % 2 == 0,
        x if x.starts_with("rnd:") => {
            let (p, k) = x[4..].split_once(':').unwrap();
            let men = fen.split(' ').next().unwrap().bytes().filter(|b| b.is_ascii_alphabetic()).count();
            hash(&[(men / k.parse::<usize>().unwrap()) as u8], GAME.with(|g| g.get())) % 100 < p.parse().unwrap()
        }
        "tactical" => tactical(board, fen),
        "pawns12" => both('p') >= 12,
        // Two or more pawns that stand head to head; kings on opposite wings with pieces left; a passed pawn on either side.
        "blocked" => pawns(fen).0 >= 2,
        "wings" => pawns(fen).2 && phase >= 12,
        "passed" => pawns(fen).1 > 0,
        x => panic!("class {x}"),
    }
}

fn pawns(fen: &str) -> (i32, i32, bool) {
    let mut g = [[' '; 8]; 8];
    for (r, row) in fen.split(' ').next().unwrap().split('/').enumerate() {
        let mut f = 0;
        for c in row.chars() {
            match c.to_digit(10) { Some(k) => f += k as usize, None => { g[r][f] = c; f += 1; } }
        }
    }
    let (mut blocked, mut passed, mut king) = (0, 0, [0usize; 2]);
    for r in 0..8 {
        for f in 0..8usize {
            let near = |c: char, rows: std::ops::Range<usize>| rows.into_iter().any(|x| (f.saturating_sub(1)..=(f + 1).min(7)).any(|y| g[x][y] == c));
            match g[r][f] {
                'P' => { blocked += (r > 0 && g[r - 1][f] == 'p') as i32; passed += !near('p', 0..r) as i32; }
                'p' => passed += !near('P', r + 1..8) as i32,
                'K' => king[0] = f,
                'k' => king[1] = f,
                _ => {}
            }
        }
    }
    (blocked, passed, (king[0] < 3) != (king[1] < 3))
}

/// A capture or promotion that gains or holds material is there.
fn tactical(_: &Board, fen: &str) -> bool {
    let mut b = Board::new();
    b.set_fen(fen);
    let mut moves = Vec::new();
    b.generate_legal_moves(true, &mut moves);
    moves.iter().any(|&m| crate::search::see_ge(&b, m, 0))
}

pub(crate) fn eval(board: &Board, own: i32) -> i32 {
    ST.with(|x| {
        let mut x = x.borrow_mut();
        let s = x.get_or_insert_with(open);
        match &s.mode {
            Mode::Off | Mode::Level => return own,
            Mode::Own => return (own as f64 * s.mul).round() as i32,
            _ => {}
        }
        let fen = crate::datagen::board_to_fen(board);
        let ask = match &s.mode {
            Mode::In(c) => class(c, board, &fen, own),
            Mode::Not(c) => !class(c, board, &fen, own),
            _ => true,
        };
        if !ask { return own; }
        let v = theirs(s.ext.as_mut().unwrap(), s.mul, &fen).unwrap_or(own);
        if s.mode == Mode::Nil { own } else { v }
    })
}

/// Modes level and rank: what is added to every value of this search, for the side to move.
#[inline]
pub(crate) fn shift(board: &Board) -> i32 {
    ST.with(|x| if let Some(s) = x.borrow_mut().as_mut() { note(s, board) });
    ST.with(|x| x.borrow().as_ref().map_or(0, |s| if board.side_to_move == Color::White { s.shift } else { -s.shift }))
}

fn note(s: &mut State, board: &Board) {
    let Some((n, last)) = &mut s.log else { return };
    let fen = crate::datagen::board_to_fen(board);
    let c = match &s.mode { Mode::In(c) => class(c, board, &fen, 0), Mode::Not(c) => !class(c, board, &fen, 0), _ => return };
    let ply = board.nnue.as_ref().unwrap().top;
    n[0] += 1;
    n[1] += c as u64;
    if let Some(Some(p)) = ply.checked_sub(1).map(|p| last[p]) { n[2] += 1; n[3] += (p != c) as u64; }
    last[ply] = Some(c);
    last[ply + 1..].fill(None);
}

/// Before every search: the mean of theirs less ours, White's view, over the root and its replies that are not check.
pub(crate) fn root(board: &Board, net: Option<std::sync::Arc<crate::nnue::Network>>) {
    ST.with(|x| {
        let mut x = x.borrow_mut();
        let s = x.get_or_insert_with(open);
        if s.mode != Mode::Level && s.mode != Mode::Rank { return; }
        let mut b = Board::new();
        b.set_fen(&crate::datagen::board_to_fen(board));
        b.attach_nnue(net);
        let (mut sum, mut n, mut moves) = (0i64, 0i64, Vec::new());
        b.generate_legal_moves(false, &mut moves);
        let mut add = |b: &Board| {
            if b.is_in_check(b.side_to_move) { return; }
            let own = crate::eval::eval_for_side(b);
            if let Some(v) = theirs(s.ext.as_mut().unwrap(), s.mul, &crate::datagen::board_to_fen(b)) {
                let d = (v - own).clamp(-1000, 1000) as i64;
                sum += if b.side_to_move == Color::White { d } else { -d };
                n += 1;
            }
        };
        add(&b);
        for m in moves {
            let u = b.make_move(m);
            add(&b);
            b.undo_move(m, u);
        }
        let d = if n > 0 { (sum / n) as i32 } else { 0 };
        s.shift = if s.mode == Mode::Level { d } else { -d };
    })
}

pub(crate) fn handle(cmd: &str, board: &mut Board, net: Option<std::sync::Arc<crate::nnue::Network>>) {
    if cmd == "extlog" {
        ST.with(|x| if let Some((n, _)) = x.borrow().as_ref().and_then(|s| s.log.as_ref()) { println!("extlog {} {} {} {}", n[0], n[1], n[2], n[3]) });
        crate::uci::flush_stdout();
        return;
    }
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
'''
open(d + "ext.rs", "w").write(EXT)
