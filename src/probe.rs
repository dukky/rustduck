//! Select one reduced quiet for a deterministic replay. Diagnostic builds only.
use std::cell::Cell;

#[derive(Clone, Copy)]
struct Probe {
    target: u64,
    delta: i32,
    failed_cut: bool,
    seen: u64,
}

thread_local! {
    static STATE: Cell<Option<Probe>> = const { Cell::new(None) };
}

pub(crate) fn configure(args: &str) {
    let mut fields = args.split_whitespace();
    let target = fields.next().unwrap().parse().unwrap();
    let delta = fields.next().unwrap().parse().unwrap();
    assert!((-1..=2).contains(&delta));
    let failed_cut = fields.next() == Some("failed-cut");
    STATE.set(Some(Probe { target, delta, failed_cut, seen: 0 }));
}

pub(crate) fn select(failed_cut: bool) -> Option<(u64, Option<i32>)> {
    let mut probe = STATE.get()?;
    if probe.failed_cut && !failed_cut {
        return None;
    }
    probe.seen += 1;
    let selected = probe.target == probe.seen;
    let delta = probe.delta;
    STATE.set(Some(probe));
    (selected || probe.target == 0).then_some((probe.seen, selected.then_some(delta)))
}

pub(crate) fn report() {
    if let Some(probe) = STATE.take() {
        println!("probe_count {}", probe.seen);
    }
}

#[derive(Clone, Copy, Default)]
struct Singular {
    mode: SingularMode,
    verification_depth: usize,
    extension_depth: usize,
    verification_nodes: u64,
    extended_nodes: u64,
    // Remaining depth <=8, 9–12, >=13; PV then non-PV.
    // Columns: attempts, positive verdicts, outer verification nodes.
    bins: [[u64; 3]; 6],
}

thread_local! {
    static SINGULAR: Cell<Option<Singular>> = const { Cell::new(None) };
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SingularMode {
    #[default]
    Original,
    Shallow,
    ConfirmExtension,
}

pub(crate) fn start_singular(mode: SingularMode) {
    SINGULAR.set(Some(Singular { mode, ..Singular::default() }));
}

pub(crate) fn confirm_extension() -> bool {
    SINGULAR.get().is_some_and(|census| census.mode == SingularMode::ConfirmExtension)
}

pub(crate) fn singular_offset(depth: i32, pv: bool) -> i32 {
    if !pv && (9..=12).contains(&depth) && SINGULAR.get().is_some_and(|census| census.mode != SingularMode::Original) {
        2
    } else {
        0
    }
}

pub(crate) fn begin_verification() {
    if let Some(mut census) = SINGULAR.get() {
        census.verification_depth += 1;
        SINGULAR.set(Some(census));
    }
}

pub(crate) fn end_verification(depth: i32, pv: bool, positive: bool, nodes: u64) {
    if let Some(mut census) = SINGULAR.get() {
        census.verification_depth -= 1;
        let group = usize::from(depth > 8) + usize::from(depth > 12);
        let bin = &mut census.bins[group * 2 + usize::from(!pv)];
        bin[0] += 1;
        bin[1] += u64::from(positive);
        if census.verification_depth == 0 {
            bin[2] += nodes;
            census.verification_nodes += nodes;
        }
        SINGULAR.set(Some(census));
    }
}

pub(crate) fn begin_extension() -> Option<(bool, u64)> {
    let mut census = SINGULAR.get()?;
    let outer = census.verification_depth == 0 && census.extension_depth == 0;
    census.extension_depth += 1;
    let verified_before = census.verification_nodes;
    SINGULAR.set(Some(census));
    Some((outer, verified_before))
}

pub(crate) fn end_extension((outer, verified_before): (bool, u64), nodes: u64) {
    let mut census = SINGULAR.get().unwrap();
    census.extension_depth -= 1;
    if outer {
        census.extended_nodes += nodes - (census.verification_nodes - verified_before);
    }
    SINGULAR.set(Some(census));
}

pub(crate) fn report_singular() {
    if let Some(census) = SINGULAR.take() {
        println!("singular_verification_nodes {}", census.verification_nodes);
        println!("singular_extended_nodes {}", census.extended_nodes);
        println!("singular_bins {:?}", census.bins);
    }
}
