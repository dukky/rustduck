use std::io::Write;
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
        // A stop can unwind through a re-search after reaching the budget.
        // Report actual work, even if it exceeds the requested limit.
        let nodes = summary
            .strip_prefix("info nodes ")
            .unwrap()
            .split_once(" time ")
            .unwrap()
            .0
            .parse::<u64>()
            .unwrap();
        assert!(nodes >= limit, "{text}");
        assert!(summary.contains(" nps "));
        assert!(!summary.contains(" depth "));
    }
}
