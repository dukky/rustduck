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

/// The match runner silently drops an option that `uci` does not list.
#[test]
fn the_search_switches_are_listed_and_off() {
    let output = Command::new(env!("CARGO_BIN_EXE_rustduck")).arg("uci").arg("quit").output().unwrap();
    let text = String::from_utf8(output.stdout).unwrap();
    for name in ["FailLowCreditPct", "TtCutCreditPct", "LmrAlphaRaised1024", "LmrQuickRefute1024", "LmrSlowRefute1024"] {
        assert!(text.contains(&format!("option name {name} type spin default 0 min 0 max ")), "{name} in {text}");
    }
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
