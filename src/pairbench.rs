//! Measurement only, in builds with `PAIR_MEASURE`: what lists of chosen pairs cost (docs/pair-engine-2027-01-01.md).
//! `pairbench NODES ROUNDS FILE|- LISTS`: searches each position (`-`: the bench's) once without pairs and records all
//! evaluations; then in each round with every list in random order, each evaluation returning the recorded value: the
//! same tree, in one process and from one build. LISTS: numbers of lists in `PAIR_LISTS`, `-` for none, by commas; with an `o` behind, relations of two men that attack each other count once. CPU
//! time by position and list goes to the file `PAIR_OUT`.
#![allow(static_mut_refs)]
use crate::{Board, EngineState};

static mut LIST: usize = usize::MAX;
/// 0 off, 1 record, 2 replay.
static mut MODE: u32 = 0;
static mut TAPE: Vec<i32> = Vec::new();
static mut AT: usize = 0;
/// Updates, rows changed, and blocker candidates, if counted.
pub(crate) static mut COUNT: [u64; 4] = [0; 4];
static mut ONCE: bool = false;

#[inline(always)]
pub(crate) fn once() -> bool {
    unsafe { ONCE }
}

/// Rows of relations changed, both sides.
pub(crate) static mut RELATIONS: u64 = 0;
pub(crate) const COUNTING: bool = option_env!("PAIR_COUNT").is_some();

#[inline(always)]
pub(crate) fn list() -> usize {
    // SAFETY (this file): one thread.
    unsafe { LIST }
}

#[inline(always)]
pub(crate) fn tape(e: i32) -> i32 {
    unsafe {
        match MODE {
            0 => e,
            1 => {
                TAPE.push(e);
                e
            }
            _ => {
                let r = *TAPE.get_unchecked(AT);
                AT += 1;
                std::hint::black_box(e);
                r
            }
        }
    }
}

fn cpu_ns() -> u64 {
    // On Linux the time this thread ran; elsewhere the clock.
    if let Ok(s) = std::fs::read_to_string("/proc/thread-self/schedstat") {
        return s.split(' ').next().unwrap().parse().unwrap();
    }
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64
}

pub(crate) fn run(cmd: &str, board: &mut Board, engine: &mut EngineState) {
    let w: Vec<&str> = cmd.split_whitespace().collect();
    let (nodes, rounds): (usize, usize) = (w[1].parse().unwrap(), w[2].parse().unwrap());
    let which: Vec<(usize, bool)> = w[4].split(',').map(|x| (x.trim_end_matches('o').parse().unwrap_or(usize::MAX), x.ends_with('o'))).collect();
    let fens: Vec<String> = match w[3] {
        "-" => crate::uci::BENCH_FENS.iter().map(|f| f.to_string()).collect(),
        f => std::fs::read_to_string(f).unwrap().lines().map(String::from).collect(),
    };
    engine.own_book = false;
    engine.threads = 1;
    engine.set_hash(16);
    let go = |fen: &str, board: &mut Board, engine: &mut EngineState| {
        engine.clear_for_new_game();
        crate::uci::handle_position(&format!("position fen {fen}"), board, engine);
        if let Some(n) = board.nnue.as_mut() {
            n.forget_relations();
        }
        let t = cpu_ns();
        crate::search::handle_go(&format!("go nodes {nodes}"), board, engine);
        (cpu_ns() - t, engine.last_search_nodes)
    };
    let mut seed = std::process::id() as u64 * 2654435761 + 1;
    let mut out = String::new();
    unsafe {
        for (i, fen) in fens.iter().enumerate() {
            (LIST, MODE, ONCE) = (usize::MAX, 1, false);
            TAPE.clear();
            let (_, nodes) = go(fen, board, engine);
            let evals = TAPE.len();
            MODE = 2;
            for r in 0..rounds {
                let mut o: Vec<usize> = (0..which.len()).collect();
                for k in (1..o.len()).rev() {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    o.swap(k, (seed >> 33) as usize % (k + 1));
                }
                for k in o {
                    (AT, LIST, COUNT, RELATIONS) = (0, which[k].0, [0; 4], 0);
                    ONCE = which[k].1;
                    let (ns, n) = go(fen, board, engine);
                    assert!(n == nodes && AT == evals, "list {k}: {n} nodes not {nodes}, {AT} evaluations not {evals}");
                    let c = COUNT;
                    out += &format!("{i}\t{r}\t{k}\t{}\t{ns}\t{nodes}\t{evals}\t{}\t{}\t{}\t{}\t{}\n", LIST as isize, c[0], c[1], c[2], c[3], RELATIONS);
                }
            }
        }
        (LIST, MODE, ONCE) = (usize::MAX, 0, false);
    }
    std::fs::write(crate::env_var("PAIR_OUT").unwrap_or("pairbench.tsv".into()), out).unwrap();
}
