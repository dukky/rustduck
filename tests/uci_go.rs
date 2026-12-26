use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

struct Engine {
    child: Child,
    lines: mpsc::Receiver<String>,
}

impl Engine {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rustduck"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, lines }
    }

    fn send(&mut self, commands: &str) {
        let input = self.child.stdin.as_mut().unwrap();
        writeln!(input, "{commands}").unwrap();
        input.flush().unwrap();
    }

    fn read_until(&self, prefix: &str) -> String {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let line = self.lines.recv_timeout(deadline.saturating_duration_since(Instant::now())).unwrap();
            if line.starts_with(prefix) {
                return line;
            }
            if line.starts_with("bestmove ") {
                panic!("received {line} before {prefix}");
            }
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn searchmoves_filters_before_book_and_keeps_following_limits() {
    let mut engine = Engine::start();
    engine.send("setoption name OwnBook value true\nposition startpos");
    engine.send("go searchmoves a2a3 e2e5 depth 2");
    assert!(engine.read_until("info depth 2 ").contains(" pv a2a3"));
    assert_eq!(engine.read_until("bestmove "), "bestmove a2a3");
    engine.send("go depth 1 searchmoves e2e5");
    assert_eq!(engine.read_until("bestmove "), "bestmove 0000");
}

#[test]
fn infinite_go_ignores_book_and_unwinds_on_quit_or_eof() {
    for quit in [true, false] {
        let mut engine = Engine::start();
        engine.send("setoption name OwnBook value true\nposition startpos\ngo infinite");
        engine.read_until("info depth 1 ");
        if quit {
            engine.send("quit");
        } else {
            drop(engine.child.stdin.take());
        }
        engine.read_until("bestmove ");
        assert!(matches!(
            engine.lines.recv_timeout(Duration::from_secs(5)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }
}

#[test]
fn movetime_keeps_the_move_overhead_in_reserve() {
    let mut engine = Engine::start();
    engine.send("setoption name Move Overhead value 1900\nposition startpos\nisready");
    engine.read_until("readyok");
    let start = Instant::now();
    engine.send("go movetime 2000");
    engine.read_until("bestmove ");
    let took = start.elapsed();
    assert!(took < Duration::from_millis(1500), "answered after {took:?}");
    // An overhead above the move time leaves the least time, not none.
    engine.send("go movetime 100");
    assert_ne!(engine.read_until("bestmove "), "bestmove 0000");
}

#[test]
fn isready_is_answered_during_an_infinite_search() {
    for burst in [true, false] {
        for _ in 0..5 {
            let mut engine = Engine::start();
            if burst {
                // One write: the reader has all of it before the search starts.
                engine.send("position startpos\ngo infinite\nisready");
            } else {
                engine.send("position startpos\ngo infinite");
                engine.read_until("info depth 1 ");
                engine.send("isready");
            }
            // read_until panics on an earlier bestmove.
            engine.read_until("readyok");
            engine.send("stop");
            engine.read_until("bestmove ");
            engine.send("isready");
            engine.read_until("readyok");
        }
    }
}

#[test]
fn readyok_follows_the_option_changes_before_it() {
    // A missing net file is reported when the option is applied.
    let option = "setoption name EvalFile value /nonexistent.bin";
    for burst in ["", "\nposition startpos\ngo infinite"] {
        let mut engine = Engine::start();
        engine.send(&format!("{option}{burst}\nisready"));
        let first = loop {
            let line = engine.lines.recv_timeout(Duration::from_secs(5)).unwrap();
            if line == "readyok" || line.starts_with("info string EvalFile error") {
                break line;
            }
        };
        assert_ne!(first, "readyok");
        engine.read_until("readyok");
        engine.send("stop");
    }
    // Queued behind a search that ends by itself: still answered.
    let mut engine = Engine::start();
    engine.send("position startpos\ngo depth 1\ngo depth 2\nisready");
    let mut left = vec!["bestmove", "bestmove", "readyok"];
    while !left.is_empty() {
        let line = engine.lines.recv_timeout(Duration::from_secs(5)).unwrap();
        if let Some(i) = left.iter().position(|p| line.starts_with(p)) {
            left.remove(i);
        }
    }
}
