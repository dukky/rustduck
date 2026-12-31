use std::io::{BufRead, Write};
use std::process::{Command, Stdio};

#[test]
fn interrupted_iteration_reports_total_without_claiming_a_new_depth() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_rustduck"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    // Stop before depth one, then partway through a later iteration.
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            b"setoption name Hash value 1\nposition startpos\ngo nodes 1\ngo nodes 10000\nquit\n",
        )
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let mut lines = text.lines();
    for limit in [1, 10_000] {
        let mut last = None;
        let mut depth_seen = false;
        loop {
            let line = lines.next().expect("missing bestmove");
            if line.starts_with("bestmove ") {
                break;
            }
            depth_seen |= line.starts_with("info depth ");
            last = Some(line);
        }
        assert_eq!(depth_seen, limit > 1);
        let summary = last.unwrap();
        // Single-thread cancellation must unwind without re-searching.
        let nodes = summary
            .strip_prefix("info nodes ")
            .unwrap()
            .split_once(" time ")
            .unwrap()
            .0
            .parse::<u64>()
            .unwrap();
        assert_eq!(nodes, limit, "{text}");
        assert!(summary.contains(" nps "));
        assert!(!summary.contains(" depth "));
    }
}

struct Engine {
    child: std::process::Child,
    lines: std::io::Lines<std::io::BufReader<std::process::ChildStdout>>,
}

impl Engine {
    fn new(threads: usize) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rustduck"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
        let mut e = Self { child, lines };
        e.send(&format!("setoption name Hash value 1\nsetoption name Threads value {threads}\nposition startpos\n"));
        e
    }

    fn send(&mut self, text: &str) {
        self.child.stdin.as_mut().unwrap().write_all(text.as_bytes()).unwrap();
    }

    /// Nodes last reported before the move, and iterations finished.
    fn result(&mut self) -> (u64, usize) {
        let (mut nodes, mut depths) = (0, 0);
        loop {
            let line = self.lines.next().expect("missing bestmove").unwrap();
            if line.starts_with("bestmove ") {
                return (nodes, depths);
            }
            depths += line.starts_with("info depth ") as usize;
            let words: Vec<&str> = line.split_whitespace().collect();
            if let Some(i) = words.iter().position(|w| *w == "nodes") {
                let now = words[i + 1].parse().unwrap();
                assert!(now >= nodes, "the count went back: {line}");
                nodes = now;
            }
        }
    }
}

#[test]
fn all_threads_together_keep_to_the_node_limit() {
    for threads in [1, 2, 4, 8] {
        let mut engine = Engine::new(threads);
        for round in 0..3 {
            for limit in [1, 1000, 2047, 2048, 2049, 100_000] {
                engine.send(&format!("go nodes {limit}\n"));
                let (nodes, depths) = engine.result();
                let what = format!("{nodes} of {limit}, {threads} threads, round {round}");
                assert!(nodes <= limit, "{what}");
                // A helper that waits for a core may still hold its last chunk.
                assert!(nodes + 512 * (threads as u64 - 1) >= limit, "{what}");
                assert!(threads > 1 || nodes == limit, "{what}");
                assert!(depths > 0 || limit == 1, "no iteration finished: {what}");
            }
        }
        // Ended by depth, then by `stop`, long before the limit.
        engine.send("go depth 2 nodes 100000\n");
        assert_eq!(engine.result().1, 2);
        engine.send("go nodes 1000000000\n");
        std::thread::sleep(std::time::Duration::from_millis(100));
        engine.send("stop\n");
        assert!(engine.result().0 < 1_000_000_000);
        engine.send("go nodes 2049\nquit\n");
        assert!(engine.result().0 <= 2049);
        assert!(engine.child.wait().unwrap().success());
    }
}
