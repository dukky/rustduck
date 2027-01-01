//! Measurement only (never merged): where the time of the relation inputs goes. `relsplit DEPTH ROUNDS` searches the
//! bench positions once as shipped and records every evaluation; then again with parts of the relation code switched
//! off, each evaluation returning the recorded value, so that every variant searches the same tree, in one process and
//! from one build. CPU time per position and variant goes to stderr as TSV.
#![allow(static_mut_refs)]
use crate::{Board, EngineState};

/// 0 as shipped; 1 rows of zeros, same places; 2 rows of zeros, all in one place; 3 lists worked out, nothing added;
/// 4 attack sets only; 6 those, and the sums not copied; 7 only what changed on the board (the search works out its maps);
/// 5 nothing (likewise); 8 as shipped but no row requested ahead.
pub(crate) static mut V: u32 = 0;
/// Anded to the places of rows (variant 2: 0).
pub(crate) static mut MASK: u32 = !0;
/// 0 off, 1 record, 2 replay.
pub(crate) static mut MODE: u32 = 0;
pub(crate) static mut TAPE: Vec<i32> = Vec::new();
pub(crate) static mut AT: usize = 0;
pub(crate) static mut TRACE: Option<Vec<u32>> = None;
pub(crate) static mut MORE: u32 = 0;
pub(crate) static mut PUSHES: u64 = 0;

#[inline(always)]
pub(crate) fn v() -> u32 {
    unsafe { V }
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
    #[cfg(target_arch = "x86_64")]
    if cmd.contains("check4") {
        return crate::rel::check4();
    }
    let arg = |i: usize, d: usize| cmd.split_whitespace().nth(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    let (depth, rounds) = (arg(1, 12), arg(2, 20));
    let which: Vec<u32> = cmd.split_whitespace().nth(3).unwrap_or("0,0,1,2,3,4,5").split(',').map(|x| x.parse().unwrap()).collect();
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
        crate::search::handle_go(&if depth > 1000 { format!("go nodes {depth}") } else { format!("go depth {depth}") }, board, engine);
        (cpu_ns() - t, engine.last_search_nodes)
    };
    let mut seed = std::process::id() as u64 * 2654435761 + 1;
    let trace = crate::env_var("RELTRACE").ok();
    let mut out = String::new();
    // RELPOS: a file of positions in place of the bench ones, each searched for DEPTH nodes if that is above 1,000.
    let fens: Vec<String> = match crate::env_var("RELPOS") {
        Ok(f) => std::fs::read_to_string(f).unwrap().lines().map(String::from).collect(),
        _ => crate::uci::BENCH_FENS.iter().map(|f| f.to_string()).collect(),
    };
    unsafe {
        if trace.is_some() {
            TRACE = Some(Vec::new());
        }
        for (i, fen) in fens.iter().enumerate() {
            (V, MASK, MODE) = (0, !0, 1);
            TAPE.clear();
            if let Some(t) = &mut TRACE {
                t.push(0xFFFF_FFFF);
            }
            PUSHES = 0;
            let (_, nodes) = go(fen, board, engine);
            let evals = TAPE.len();
            out += &format!("#\t{i}\t{nodes}\t{evals}\t{PUSHES}\n");
            if trace.is_some() {
                continue;
            }
            MODE = 2;
            for r in 0..rounds {
                let mut o: Vec<usize> = (0..which.len()).collect();
                for k in (1..o.len()).rev() {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    o.swap(k, (seed >> 33) as usize % (k + 1));
                }
                for k in o {
                    AT = 0;
                    V = which[k];
                    MASK = if matches!(V, 2 | 3) { 0 } else { !0 };
                    let (ns, n) = go(fen, board, engine);
                    assert!(n == nodes && AT == evals, "variant {V}: {n} nodes not {nodes}, {AT} evals not {evals}");
                    out += &format!("{i}\t{r}\t{k}\t{V}\t{ns}\t{nodes}\t{evals}\n");
                }
            }
        }
        if let (Some(f), Some(t)) = (trace, &TRACE) {
            let b: Vec<u8> = t.iter().flat_map(|x| x.to_le_bytes()).collect();
            std::fs::write(f, b).unwrap();
        }
    }
    std::fs::write(crate::env_var("RELOUT").unwrap_or("relsplit.tsv".into()), out).unwrap();
}
