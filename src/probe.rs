//! Diagnostic UCI extension: probe <one-based fail-low ordinal or 0 for census> <arm>.
//! Use a fresh ucinewgame and a single thread per replay.
use std::cell::Cell;

#[derive(Clone, Copy, Default)]
struct Probe {
    target: u64,
    arm: u8,
    near: bool,
    seen: u64,
    refreshes: u64,
    multi: u64,
    redundant: u64,
}

thread_local! {
    static STATE: Cell<Option<Probe>> = const { Cell::new(None) };
}

pub(crate) fn configure(args: &str) {
    let mut fields = args.split_whitespace();
    let target = fields.next().unwrap().parse().unwrap();
    let arm = fields.next().unwrap().parse().unwrap();
    assert!(arm <= 3);
    let near = fields.next() == Some("near");
    STATE.set(Some(Probe { target, arm, near, ..Probe::default() }));
}

pub(crate) fn refresh(chunks: usize) {
    if let Some(mut p) = STATE.get() {
        p.refreshes += 1;
        p.multi += u64::from(chunks > 1);
        p.redundant += chunks.saturating_sub(1) as u64;
        STATE.set(Some(p));
    }
}

pub(crate) fn select(rank: usize, margin: i32) -> Option<u8> {
    let mut p = STATE.get()?;
    if p.near && (rank > 8 || margin > 25) {
        return None;
    }
    p.seen += 1;
    STATE.set(Some(p));
    (p.seen == p.target).then_some(p.arm)
}

pub(crate) fn report() {
    if let Some(p) = STATE.take() {
        println!("probe_counts {} {} {} {}", p.seen, p.refreshes, p.multi,
                 p.redundant * 2 * crate::nnue::H as u64);
    }
}
