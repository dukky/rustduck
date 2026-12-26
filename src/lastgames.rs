//! Games between two last layers of the net (`cargo build --release --features lastlayer`; not in
//! a normal build): the engine's side of tuning the 8 x 33 numbers `W3` and `b3` of
//! `nnue_head.rs` on game results. `docs/last-layer-tune.md` has the method and the rules.
//!
//! `lastgames key=value ...` on the command line or as a UCI-loop command:
//!
//! ```text
//! mode=match  A=FILE B=FILE                 two layers (264 numbers, `scripts/net_last_layer.py read`;
//!                                           `net` is the embedded net's own)
//! mode=tune   base=FILE dirs=FILE use=K c=STEP [seed=1] [judge=1] [judgeby=FILE] [scale=160]
//! both        starts=FENS log=FILE from=0 to=PAIRS nodes=N threads=T [skip=OPENING] [hash=16]
//! ```
//!
//! A tune's pair of games (one opening, colours changed) is played by `base` moved by `+s c` and
//! by `-s c` along the first `use` directions of every bucket, the signs `s` drawn from the seed
//! and the number of the pair. The log has a line a pair, the same as the program on the card
//! writes (engine-learning, `cuda/rdlast.h`), so games of both can go into one tune:
//!
//! ```text
//! P pair plus's-score-as-White plus's-score-as-Black  y0 .. y7 .
//! ```
//!
//! `y` is what the plus player's expected score gained while the game stood in each output
//! bucket: the value at the first position below the bucket (the result, if the game ended
//! first) less the value at its first position, mean of the two games. The values come from
//! searches with the net's own last layer (or `judgeby`, for a tune that starts from another one:
//! a judge must not know the answer) and empty tables: a judge that knows no signs.
//! The same command goes on from its log.

use crate::nnue::head::{LastLayer, LAST_WORDS};
use crate::search::{handle_go, LAST_SEARCH_SCORE, QUIET_SEARCH};
use crate::tt::board_hash;
use crate::*;
use std::collections::{HashMap, HashSet};
use std::io::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const BUCKETS: usize = 8;
const N: usize = LAST_WORDS / BUCKETS;
/// The rules by which the card's program ends a decided or dead game (its `EndRule`).
const WIN_SCORE: i32 = 1200;
const WIN_PLIES: usize = 8;
const DRAW_SCORE: i32 = 20;
const DRAW_PLIES: usize = 16;
const DRAW_FROM: usize = 80;
const MAX_PLIES: usize = 300;

type Words = Vec<f64>;

struct Dir {
    bucket: usize,
    d: Vec<f64>,
}

struct Job {
    tune: bool,
    judge: bool,
    judge_by: Words,
    base: Words,
    sides: [Words; 2],
    dirs: Vec<Dir>,
    c: f64,
    seed: u64,
    scale: f64,
    go: String,
    hash: usize,
    starts: Vec<String>,
    skip: usize,
    todo: Vec<usize>,
    next: AtomicUsize,
    log: Mutex<std::fs::File>,
    done: Mutex<Totals>,
}

#[derive(Default)]
struct Totals {
    pairs: usize,
    plies: u64,
    nodes: u64,
    judge_nodes: u64,
}

fn mix64(x: u64) -> u64 {
    let x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The signs of a pair, +1 or -1 a direction.
fn signs(seed: u64, pair: usize, n: usize) -> Vec<f64> {
    let r = mix64(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(pair as u64 + 1));
    (0..n as u64).map(|j| if mix64(r.wrapping_add(j)) >> 40 & 1 == 1 { 1.0 } else { -1.0 }).collect()
}

fn read_layer(path: &str, own: &Words) -> Result<Words, String> {
    if path == "net" {
        return Ok(own.clone());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let words: Vec<f64> = text.split_whitespace().map(|x| x.parse::<i32>().map(f64::from)).collect::<Result<_, _>>().map_err(|e| format!("{path}: {e}"))?;
    if words.len() != LAST_WORDS {
        return Err(format!("{path}: {} numbers, not {LAST_WORDS}", words.len()));
    }
    Ok(words)
}

/// As a net file would hold it: whole 16-bit words.
fn layer(words: &Words) -> Box<LastLayer> {
    let w: Vec<i16> = words.iter().map(|x| x.round().clamp(-32768.0, 32767.0) as i16).collect();
    Box::new(LastLayer::from_words(&w))
}

fn bucket(board: &Board) -> usize {
    let n = board.squares.iter().flatten().count();
    (n.saturating_sub(2) * BUCKETS / 32).min(BUCKETS - 1)
}

/// Neither side can mate: at most one minor piece, or bishops of one square colour only.
fn dead_material(board: &Board) -> bool {
    let (mut knights, mut bishops, mut colours) = (0, 0, [false; 2]);
    for (s, p) in board.squares.iter().enumerate().filter_map(|(s, p)| p.map(|p| (s, p))) {
        match p.kind {
            PieceType::King => {}
            PieceType::Knight => knights += 1,
            PieceType::Bishop => {
                bishops += 1;
                colours[(s / 8 + s % 8) & 1] = true;
            }
            _ => return false,
        }
    }
    knights + bishops <= 1 || (knights == 0 && !(colours[0] && colours[1]))
}

/// The verdict on scores (White's view) by the end rule: White's result, if there is one.
fn verdict(scores: &[i32]) -> Option<f64> {
    if scores.len() >= WIN_PLIES {
        let last = &scores[scores.len() - WIN_PLIES..];
        if last.iter().all(|&s| s >= WIN_SCORE) {
            return Some(1.0);
        }
        if last.iter().all(|&s| s <= -WIN_SCORE) {
            return Some(0.0);
        }
    }
    (scores.len() >= DRAW_FROM && scores[scores.len() - DRAW_PLIES..].iter().all(|s| s.abs() <= DRAW_SCORE)).then_some(0.5)
}

struct Entry {
    ply: usize,
    bucket: usize,
    white: bool,
}

struct Player {
    board: Board,
    engines: [hugebox::HugeBox<EngineState>; 2],
    moves: Vec<Move>,
}

impl Player {
    fn new(job: &Job) -> Self {
        let make = || {
            let mut e = hugebox::HugeBox::new(EngineState::new());
            e.set_hash(job.hash);
            e.own_book = false;
            e.threads = 1;
            e
        };
        Self { board: Board::new(), engines: [make(), make()], moves: Vec::new() }
    }

    /// One game; `layers[p]` is player p's, player `white` has White. Returns White's result and
    /// the values (White's view) at the first position of every bucket after the opening's.
    fn game(&mut self, job: &Job, fen: &str, layers: &[Box<LastLayer>; 2], own: &LastLayer, white: usize, t: &mut Totals) -> (f64, usize, Vec<(usize, f64)>) {
        let board = &mut self.board;
        board.set_fen(fen);
        let zobrist = self.engines[0].zobrist.clone();
        let mut keys = vec![board_hash(board, &zobrist)];
        for e in self.engines.iter_mut() {
            e.clear_for_new_game();
        }
        let first = bucket(board);
        let (mut now, mut entries, mut boards) = (first, Vec::new(), Vec::new());
        let mut scores: Vec<i32> = Vec::new();
        let result = loop {
            board.generate_legal_moves(false, &mut self.moves);
            let to_move_white = board.side_to_move == Color::White;
            if self.moves.is_empty() {
                break if !board.is_in_check(board.side_to_move) { 0.5 } else if to_move_white { 0.0 } else { 1.0 };
            }
            let window = (board.halfmove_clock as usize + 1).min(keys.len());
            let last = keys[keys.len() - 1];
            if board.halfmove_clock >= 100 || dead_material(board) || keys[keys.len() - window..].iter().filter(|&&k| k == last).count() >= 3 {
                break 0.5;
            }
            if let Some(v) = verdict(&scores) {
                break v;
            }
            if scores.len() >= MAX_PLIES {
                break 0.5;
            }
            let b = bucket(board);
            if b < now {
                now = b;
                entries.push(Entry { ply: keys.len(), bucket: b, white: to_move_white });
                if job.judge {
                    boards.push(board.clone());
                }
            }
            let p = if to_move_white { white } else { 1 - white };
            let e = &mut self.engines[p];
            e.position_history.clone_from(&keys);
            layers[p].set_active();
            let mv = handle_go(&job.go, board, e).and_then(|u| parse_uci_move(board, &u)).expect("a legal move");
            t.nodes += e.last_search_nodes;
            let s = LAST_SEARCH_SCORE.with(|s| s.get());
            scores.push(if to_move_white { s } else { -s });
            let _ = board.make_move(mv);
            keys.push(board_hash(board, &zobrist));
        };
        t.plies += scores.len() as u64;
        let mut values = Vec::new();
        if job.judge {
            own.set_active();
            for (e, b) in entries.iter().zip(boards.iter_mut()) {
                let judge = &mut self.engines[0];
                judge.clear_for_new_game();
                judge.position_history.extend_from_slice(&keys[..e.ply]);
                let _ = handle_go(&job.go, b, judge);
                t.judge_nodes += judge.last_search_nodes;
                let s = LAST_SEARCH_SCORE.with(|s| s.get()) as f64;
                values.push((e.bucket, 1.0 / (1.0 + (-(if e.white { s } else { -s }) / job.scale).exp())));
            }
        }
        LastLayer::clear_active();
        (result, first, values)
    }
}

/// What White's expected score gained in each bucket.
fn parts(result: f64, first: usize, values: &[(usize, f64)]) -> [f64; BUCKETS] {
    let mut y = [0.0; BUCKETS];
    // The opening's own value is the same in both games of a pair and falls out of their mean.
    let (mut before, mut b) = (0.5, first);
    for &(bucket, v) in values {
        y[b] = v - before;
        (before, b) = (v, bucket);
    }
    y[b] = result - before;
    y
}

fn worker(job: &Job) {
    QUIET_SEARCH.with(|q| q.set(true));
    let mut player = Player::new(job);
    let judge = layer(&job.judge_by);
    loop {
        let Some(&pair) = job.todo.get(job.next.fetch_add(1, Ordering::Relaxed)) else { break };
        let layers = if job.tune {
            let s = signs(job.seed, pair, job.dirs.len());
            [1.0, -1.0].map(|side| {
                let mut w = job.base.clone();
                for (dir, s) in job.dirs.iter().zip(&s) {
                    for (i, d) in dir.d.iter().enumerate() {
                        w[dir.bucket * N + i] += side * job.c * s * d * 8192.0;
                    }
                }
                layer(&w)
            })
        } else {
            [layer(&job.sides[0]), layer(&job.sides[1])]
        };
        let mut t = Totals::default();
        let fen = &job.starts[job.skip + pair];
        let (w0, f0, v0) = player.game(job, fen, &layers, &judge, 0, &mut t);
        let (w1, f1, v1) = player.game(job, fen, &layers, &judge, 1, &mut t);
        let mut y = [0.0; BUCKETS];
        if job.judge {
            let (a, b) = (parts(w0, f0, &v0), parts(w1, f1, &v1));
            for k in 0..BUCKETS {
                y[k] = (a[k] - b[k]) / 2.0;
            }
        }
        let y = y.iter().map(|x| format!("{x:.5}")).collect::<Vec<_>>().join(" ");
        let line = format!("P {pair} {} {} {y} .\n", w0, 1.0 - w1);
        job.log.lock().unwrap().write_all(line.as_bytes()).expect("write the log");
        let mut d = job.done.lock().unwrap();
        d.pairs += 1;
        d.plies += t.plies;
        d.nodes += t.nodes;
        d.judge_nodes += t.judge_nodes;
    }
}

/// Elo and its 95% interval from pair scores (0 to 1).
fn elo_line(pairs: &[f64]) -> String {
    let n = pairs.len() as f64;
    let mean = pairs.iter().sum::<f64>() / n;
    let err = 1.96 * (pairs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n / (n - 1.0).max(1.0)).sqrt();
    let elo = |s: f64| -400.0 * (1.0 / s.clamp(0.002, 0.998) - 1.0).log10();
    format!("Elo {:+.2} (95% {:+.2} to {:+.2}), {} pairs", elo(mean), elo(mean - err), elo(mean + err), pairs.len())
}

pub(crate) fn run(args: &str) -> Result<(), String> {
    let mut o: HashMap<&str, &str> = HashMap::new();
    for w in args.split_whitespace() {
        let (k, v) = w.split_once('=').ok_or(format!("not key=value: {w}"))?;
        if !["mode", "A", "B", "base", "dirs", "use", "c", "seed", "judge", "judgeby", "scale", "starts", "log", "from", "to", "nodes", "threads", "skip", "hash"].contains(&k) {
            return Err(format!("unknown key: {k}"));
        }
        o.insert(k, v);
    }
    let num = |k: &str, d: f64| o.get(k).map_or(Ok(d), |v| v.parse::<f64>().map_err(|e| format!("{k}: {e}")));
    let need = |k: &str| o.get(k).copied().ok_or(format!("{k}= is missing"));
    let tune = match need("mode")? {
        "tune" => true,
        "match" => false,
        m => return Err(format!("mode {m}?")),
    };
    let own: Words = nnue::Network::embedded().last_words().iter().map(|&w| w as f64).collect();
    let (mut sides, mut base, mut dirs) = ([own.clone(), own.clone()], own.clone(), Vec::new());
    if tune {
        base = read_layer(o.get("base").copied().unwrap_or("net"), &own)?;
        let used = num("use", 0.0)? as usize;
        for l in std::fs::read_to_string(need("dirs")?).map_err(|e| e.to_string())?.lines() {
            let f: Vec<f64> = l.split_whitespace().map(|x| x.parse::<f64>()).collect::<Result<_, _>>().map_err(|e| e.to_string())?;
            if f.len() != N + 2 {
                return Err("a direction is a bucket, a number and 33 weights".into());
            }
            if (f[1] as usize) < used {
                dirs.push(Dir { bucket: f[0] as usize, d: f[2..].to_vec() });
            }
        }
        if used == 0 || dirs.len() != BUCKETS * used || num("c", 0.0)? <= 0.0 {
            return Err(format!("use= and c= are needed; {} directions found", dirs.len()));
        }
    } else {
        sides = [read_layer(need("A")?, &own)?, read_layer(need("B")?, &own)?];
    }
    let (from, to, skip) = (num("from", 0.0)? as usize, num("to", 0.0)? as usize, num("skip", 0.0)? as usize);
    let starts: Vec<String> = std::fs::read_to_string(need("starts")?).map_err(|e| e.to_string())?.lines().map(str::to_string).collect();
    if to <= from || starts.len() < skip + to {
        return Err(format!("pairs {from} to {to} from opening {skip}, of {} openings", starts.len()));
    }
    let path = need("log")?;
    let old = std::fs::read_to_string(path).unwrap_or_default();
    // Only whole lines count: a pair cut off is played again.
    let known: HashSet<usize> = old.lines().filter(|l| l.starts_with("P ") && l.ends_with(" .")).filter_map(|l| l.split(' ').nth(1)?.parse().ok()).collect();
    let mut log = std::fs::OpenOptions::new().create(true).append(true).open(path).map_err(|e| format!("{path}: {e}"))?;
    if !old.is_empty() && !old.ends_with('\n') {
        let _ = log.write_all(b"\n");
    }
    let _ = writeln!(log, "# start: {} pairs known; {args}", known.len());
    let nodes = num("nodes", 0.0)? as u64;
    if nodes == 0 {
        return Err("nodes= is missing".into());
    }
    let job = Job {
        tune,
        judge: tune && num("judge", 1.0)? != 0.0,
        judge_by: read_layer(o.get("judgeby").copied().unwrap_or("net"), &own)?,
        base,
        sides,
        dirs,
        c: num("c", 0.0)?,
        seed: num("seed", 1.0)? as u64,
        scale: num("scale", 160.0)?,
        go: format!("go nodes {nodes}"),
        hash: num("hash", 16.0)? as usize,
        starts,
        skip,
        todo: (from..to).filter(|p| !known.contains(p)).collect(),
        next: AtomicUsize::new(0),
        log: Mutex::new(log),
        done: Mutex::new(Totals::default()),
    };
    let begin = std::time::Instant::now();
    std::thread::scope(|s| {
        for _ in 0..(num("threads", 1.0)? as usize).max(1) {
            std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(s, || worker(&job)).map_err(|e| e.to_string())?;
        }
        Ok::<(), String>(())
    })?;
    let took = begin.elapsed().as_secs_f64();
    let d = job.done.lock().unwrap();
    println!(
        "{} games in {took:.0} s, {:.0} an hour; {:.3} M nodes/s, {:.1} plies a game, {:.0} nodes a move, judge {:.1}% of the nodes",
        2 * d.pairs,
        2.0 * d.pairs as f64 / took * 3600.0,
        (d.nodes + d.judge_nodes) as f64 / took / 1e6,
        d.plies as f64 / (2 * d.pairs).max(1) as f64,
        d.nodes as f64 / d.plies.max(1) as f64,
        100.0 * d.judge_nodes as f64 / (d.nodes + d.judge_nodes).max(1) as f64
    );
    let scores: Vec<f64> = std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("P ") && l.ends_with(" ."))
        .filter_map(|l| {
            let f: Vec<f64> = l.split(' ').skip(1).take(3).filter_map(|x| x.parse().ok()).collect();
            (f.len() == 3 && (from..to).contains(&(f[0] as usize))).then(|| (f[1] + f[2]) / 2.0)
        })
        .collect();
    println!("{} {}", if tune { "plus against minus:" } else { "MATCH A against B:" }, elo_line(&scores));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The card's program draws the same signs (values printed by its code).
    #[test]
    fn signs_are_the_cards() {
        for (seed, pair, want) in [(1, 0, "-++--+--+-+++-+-"), (7, 12345, "-+-+-++---++-+++")] {
            let got: String = signs(seed, pair, 16).iter().map(|&s| if s > 0.0 { '+' } else { '-' }).collect();
            assert_eq!(got, want);
        }
    }

    #[test]
    fn parts_add_up_to_the_result() {
        let y = parts(1.0, 7, &[(6, 0.6), (5, 0.4), (4, 0.9)]);
        assert!((y.iter().sum::<f64>() - 0.5).abs() < 1e-12);
        assert!((y[5] - 0.5).abs() < 1e-12 && (y[4] - 0.1).abs() < 1e-12 && y[3] == 0.0);
    }

    #[test]
    fn end_rules() {
        assert_eq!(verdict(&[1200; 7]), None);
        assert_eq!(verdict(&[-1200; 8]), Some(0.0));
        assert_eq!(verdict(&[20; 79]), None);
        assert_eq!(verdict(&[-20; 80]), Some(0.5));
        let mut s = vec![0; 80];
        s[70] = 21;
        assert_eq!(verdict(&s), None);
    }

    /// Searches with a layer set for the thread are those of a net file that holds it.
    #[test]
    fn a_layer_plays_as_its_net_file() {
        std::thread::Builder::new().stack_size(8 << 20).spawn(compare_with_file).unwrap().join().unwrap();
    }

    fn compare_with_file() {
        QUIET_SEARCH.with(|q| q.set(true));
        let own = nnue::Network::embedded().last_words();
        let changed: Vec<i16> = own.iter().enumerate().map(|(i, &w)| if i % 3 == 0 { w / 2 } else { w + 300 }).collect();
        // Each bucket's block ends with its last layer, and the blocks end the file.
        let mut file = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/net/nnue.bin")).unwrap();
        let words = nnue::head::HEAD_WORDS / BUCKETS;
        for (b, row) in changed.chunks_exact(N).enumerate() {
            let at = file.len() - 2 * ((BUCKETS - b - 1) * words + N);
            for (i, w) in row.iter().enumerate() {
                file[at + 2 * i..at + 2 * i + 2].copy_from_slice(&w.to_le_bytes());
            }
        }
        let net = std::sync::Arc::new(nnue::Network::from_bytes(&file).unwrap());
        assert_eq!(net.last_words(), changed);
        let mine = LastLayer::from_words(&changed);
        let mut differ = 0;
        for fen in [
            "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
            "r2q1rk1/pp1bbppp/2n1pn2/3p4/3P1B2/2NBPN2/PP3PPP/R2Q1RK1 w - - 0 10",
            "4rrk1/pp1n3p/3q2pQ/2p1pb2/2PP4/2P3N1/P2B2PP/4RRK1 b - - 7 19",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "8/8/1p1k4/p1p1p1p1/P1P1P1P1/1P1K4/8/2B2b2 w - - 0 40",
        ] {
            let search = |net: Option<std::sync::Arc<nnue::Network>>, layer: Option<&LastLayer>| {
                let mut e = hugebox::HugeBox::new(EngineState::new());
                e.set_hash(1);
                if let Some(n) = net {
                    e.nnue_net = Some(n);
                }
                if let Some(l) = layer {
                    l.set_active();
                }
                let mut board = Board::new();
                board.set_fen(fen);
                let key = board_hash(&board, &e.zobrist);
                e.position_history.push(key);
                let mv = handle_go("go nodes 4000", &mut board, &mut e);
                LastLayer::clear_active();
                (mv, LAST_SEARCH_SCORE.with(|s| s.get()), e.last_search_nodes)
            };
            let (a, b, plain) = (search(None, Some(&mine)), search(Some(net.clone()), None), search(None, None));
            assert_eq!(a, b, "{fen}");
            differ += (a != plain) as i32;
        }
        assert!(differ >= 4, "the changed layer must matter: {differ} of 5");
    }
}
