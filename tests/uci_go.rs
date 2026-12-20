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
fn forced_ka2_only_draws_on_the_third_occurrence() {
    // Ka2 is forced and Black has Qb2#. Returning to the position before
    // the root once cannot save White. A second return allows a claim.
    for (extra, score) in [("", "mate -1"), (" a1a2 e5e4 a2a1 e4e5", "cp 0")] {
        let mut engine = Engine::start();
        engine.send(&format!(
            "position fen 8/8/8/4q3/8/8/K1k5/8 b - - 0 1 moves e5e4 a2a1 e4e5{extra}\ngo depth 7"
        ));
        let info = engine.read_until("info depth 7 ");
        assert!(info.contains(&format!("score {score} ")), "{info}");
        assert_eq!(engine.read_until("bestmove "), "bestmove a1a2");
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
