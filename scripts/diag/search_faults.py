#!/usr/bin/env python3
"""Plant errors in the search, one at a time, and see whether the unit tests notice.

    python3 scripts/diag/search_faults.py                 all faults, about a minute each
    python3 scripts/diag/search_faults.py null lmr        only those with one of the words in their name
    python3 scripts/diag/search_faults.py --list

Works on a copy of src/ (--work, default target/faults); the checkout is not touched. For every fault it
says CAUGHT, with how many tests failed and one of them, or MISSED, separately for the search tests
that always run (src/search_rules.rs, "intents"), for the descriptions of today's rules, which never fail
a build (src/search_rules_today.rs, "today"), and for the other tests ("others", without those of the net, the
tablebases and datagen, which see no search and need most of the time and memory). A fault whose text no longer occurs
exactly once in the file is reported as STALE: the code was changed, so bring the fault up to date or
delete it. A hang counts as caught. Faults only change what the search does; the slow release settings
(LTO) are off to build faster.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
R, RT = "shared/rules.rs", "shared/runtime.rs"
S, TT, CY, M = "search.rs", "tt.rs", "cycle.rs", "main.rs"

# (area-name, file, text, replacement[, which occurrence, from 0, when it occurs more than once])
FAULTS = [
    # Transposition table and mate distance
    ("tt-lower-cut-wrong-way", R, "(bound == Bound::Lower && v >= beta)", "(bound == Bound::Lower && v <= beta)"),
    ("tt-upper-cut-off-by-one", R, "(bound == Bound::Upper && v <= alpha)", "(bound == Bound::Upper && v <= alpha + 1)"),
    ("tt-cut-at-pv", R, "tt.is_some() && ex.is_none() && !pv && tt_depth(tt) >= (if", "tt.is_some() && ex.is_none() && tt_depth(tt) >= (if"),
    ("tt-depth-one-short", R, "!pv && tt_depth(tt) >= (if", "!pv && tt_depth(tt) + 1 >= (if"),
    ("tt-moveless-entry-refused", R, "iir_min_depth() { depth - 1 } else { depth })", "iir_min_depth() { depth } else { depth })"),
    ("tt-cut-in-singular-test", R, "tt.is_some() && ex.is_none() && !pv && tt_depth(tt) >= (if", "tt.is_some() && !pv && tt_depth(tt) >= (if"),
    ("tt-mate-load-sign", TT, None, None),
    ("tt-mate-store-without-ply", RT, "score_to_tt(score, self.ply)", "score_to_tt(score, 0)"),
    ("tt-stores-corrected-eval", R, "s.store(depth, best, !check, raw, bound", "s.store(depth, best, !check, se, bound"),
    ("tt-exact-for-fail-low", R, "    let bound = if best <= alpha0 {", "    let bound = if best < alpha0 {"),
    ("tt-bound-after-alpha-moved", R, "    let bound = if best <= alpha0 {", "    let bound = if best <= alpha {"),
    ("tt-fail-low-stores-move", R, "bound, if bound == Bound::Upper { None } else { best_move }, tt_pv);", "bound, best_move, tt_pv);"),
    ("tt-refine-directions-swapped", R, "if b == Bound::Lower { max(v, t) }", "if b == Bound::Lower { min(v, t) }"),
    ("tt-restricted-root-stored", RT, "if !self.of.restricted_root { self.store", "if true { self.store"),
    ("tt-qs-exact-for-fail-low", R, "raw, if best <= alpha0 { Bound::Upper }", "raw, if best <= alpha { Bound::Upper }"),
    ("mate-distance-off-by-one", R, "beta = min(beta, MATE - ply - 1);", "beta = min(beta, MATE - ply - 3);"),
    ("mate-at-wrong-ply", R, "if pk.count() == 0 { return ply - MATE; }", "if pk.count() == 0 { return ply - MATE + 1; }"),
    ("tt-tablebase-score-at-any-clock", R, "abs(score) > TB_WIN || clock <= TB_CLOCK", "true"),
    ("tt-late-tablebase-score-moves-eval", R, "if abs(t) >= MATE - 1000 || !fits_clock(tt_score(tt), clock) { v }", "if abs(t) >= MATE - 1000 { v }"),
    # Draws
    ("draw-stalemate-is-mate", R, "{ return if check { ply - MATE } else { 0 }; }", "{ return ply - MATE; }"),
    ("draw-fifty-one-late", RT, "if clock >= 100 {", "if clock > 100 {"),
    ("draw-fifty-before-mate-qs", R, "if draw == Draw::Fifty && check { return if s.any_move()", "if false && check { return if s.any_move()", 0),
    ("draw-repetition-wrong-side", S, "let mut idx = rep_stack.len() - 3;", "let mut idx = rep_stack.len() - 2;"),
    ("draw-repetition-not-in-qs", RT, "if is_repetition(self.rep, self.key, clock) {", "if main && is_repetition(self.rep, self.key, clock) {"),
    ("draw-cycle-floor-lost", R, "{ if floor { max(v, 0) } else { v } }", "{ if floor { v } else { v } }"),
    ("draw-cycle-excluded-move-counts", RT, "ex.is_none_or(|mv| crate::cycle::upcoming_repetition_except(board, rep, key, back, mv))", "ex.is_none_or(|_| true)"),
    ("draw-cycle-behind-null-move", RT, "let back = rep.len() - 1 - null_idx;", "let back = rep.len() - 1 - null_idx.min(0);"),
    ("draw-dead-material-qs", RT, "if is_insufficient_material(self.board) {", "if main && is_insufficient_material(self.board) {"),
    # Null move
    ("null-twice", R, "-beta, -beta + 1, None, false, false, !cut", "-beta, -beta + 1, None, true, false, !cut"),
    ("null-with-pawns-only", R, "nmp_eval_margin() && s.has_pieces() {", "nmp_eval_margin() {"),
    ("null-below-beta", R, "se >= beta + nmp_eval_margin()", "se >= beta - 60 - nmp_eval_margin()"),
    ("null-returns-mate", R, "if v >= MATE - MAX_PLY { beta } else { v }", "v"),
    ("null-keeps-en-passant-off", RT, "(self.key, b.en_passant, b.halfmove_clock, b.fullmove_number) = self.nulls", "(self.key, _, b.halfmove_clock, b.fullmove_number) = self.nulls"),
    ("null-clock-not-restored", RT, "(self.key, b.en_passant, b.halfmove_clock, b.fullmove_number) = self.nulls", "(self.key, b.en_passant, _, b.fullmove_number) = self.nulls"),
    ("null-mark-left-behind", RT, "        self.of.null_idx = was as usize;\n", "        let _ = was;\n"),
    ("null-in-singular-test", R, "if allow_null && ex.is_none() && depth >= 3 && !pv && se", "if (allow_null || ex.is_some()) && depth >= 3 && !pv && se"),
    # Pruning
    ("prune-lmp-in-check", R, "        if !check && beta - alpha <= 1 {\n            if quiet && !exempt {", "        if beta - alpha <= 1 {\n            if quiet && !exempt {"),
    ("prune-lmp-at-pv", R, "        if !check && beta - alpha <= 1 {\n            if quiet && !exempt {", "        if !check {\n            if quiet && !exempt {"),
    ("prune-lmp-while-mated", R, "if depth <= 3 && best > 1000 - MATE\n", "if depth <= 3\n"),
    ("prune-futility-first-move", R, "                if idx > 0 {\n", "                if idx >= 0 {\n"),
    ("prune-killers-not-exempt", R, "let exempt = quiet && (Some(mv) == k0 || Some(mv) == k1 || Some(mv) == counter);", "let exempt = quiet && Some(mv) == k1;"),
    ("prune-futility-skips-checks", R, "hope <= alpha && !s.gives_check(&mut pk, mv) {", "hope <= alpha {"),
    ("prune-futility-bulk-skips-checks", RT, "m == ex || ci.gives_check(board, mv)", "m == ex"),
    ("prune-futility-bound-not-raised", R, "                        best = max(best, hope);  // fail-soft: the pruned move is assumed to score up to this\n", ""),
    ("prune-futility-margin-sign", R, "{ se + futility_base() + by_fullness(", "{ se - 200 - by_fullness("),
    ("prune-see-capture-sign", R, "s.see_ge(mv, -see_capture_margin() * depth", "s.see_ge(mv, see_capture_margin() * depth"),
    ("prune-see-capture-at-pv", R, "        if !check && beta - alpha <= 1 {\n            if quiet && !exempt {", "        if !check && (stage == Stage::BadCapture || beta - alpha <= 1) {\n            if quiet && !exempt {"),
    ("prune-rfp-hides-mate", R, "if depth <= RFP_MAX_DEPTH && abs(beta) < MATE - 1000 {", "if depth <= RFP_MAX_DEPTH {"),
    ("prune-rfp-improving-sign", R, "if improving { margin -= margin / 4; }", "if improving { margin += margin / 4; }"),
    ("prune-rfp-in-singular-test", R, "        if ex.is_none() && !pv {\n", "        if !pv {\n"),
    ("prune-razor-at-pv", R, "        if ex.is_none() && !pv {\n", "        if ex.is_none() && (!pv || depth <= 2) {\n"),
    ("prune-improving-wrong-ply", RT, "self.ply >= 2 && self.of.static_evals[self.ply - 2] != NO_EVAL && v > self.of.static_evals[self.ply - 2]", "self.ply >= 2 && self.of.static_evals[self.ply - 1] != NO_EVAL && v > self.of.static_evals[self.ply - 1]"),
    ("probcut-without-second-search", R, "if v >= beta + probcut_margin() && !s.stopped() {", "if v >= beta + probcut_margin() + 100_000 && !s.stopped() {"),
    ("probcut-against-plain-beta", R, "                if v >= beta + probcut_margin() {\n", "                if v >= beta {\n"),
    # Reductions and re-searches
    ("lmr-in-check", R, "let late = quiet && !check && depth", "let late = quiet && depth"),
    ("lmr-captures", R, "let late = quiet && !check && depth", "let late = !check && depth"),
    ("lmr-no-verification", R, "if red > 0 && v > alpha && !s.stopped() {", "if false && v > alpha && !s.stopped() {"),
    ("lmr-verified-too-shallow", R, "v = -negamax(s, ply + 1, depth - 1, -alpha - 1, -alpha, Some(mv), true, gives, !cut", "v = -negamax(s, ply + 1, depth - 2, -alpha - 1, -alpha, Some(mv), true, gives, !cut"),
    ("lmr-no-open-window", R, "            if v > alpha && v < beta && !s.stopped() {", "            if v > alpha + 5 && v < beta && !s.stopped() {"),
    ("lmr-cut-node-sign", R, "if q.cut_node { r += p.", "if q.cut_node { r -= p."),
    ("lmr-history-sign", RT, "prev, mv) > 0\n", "prev, mv) < 0\n"),
    ("lmr-improving-inverted", R, "if !q.improving { r += p.lmr", "if q.improving { r += p.lmr"),
    ("lmr-check-sign", R, "if q.gives_check { r -= lmr", "if q.gives_check { r += lmr"),
    ("lmr-former-pv-sign", R, "if q.was_pv { r -= tt", "if q.was_pv { r += tt"),
    ("lmr-into-quiescence", R, ">> 10, 0)), max(depth - 2, 0))", ">> 10, 0)), max(depth - 1, 0))"),
    ("lmr-can-extend", R, "Depth(max((r + lmr_round_1024()) >> 10, 0))", "Depth(max((r + lmr_round_1024()) >> 10, -1))"),
    ("lmr-table-swapped", S, "table[d][m] = ((ln_d * ln_m / div + base) * crate::tunables::LMR_ONE as f64).round() as i32;", "table[d][m] = ((ln_d * ln_m / div + base) * crate::tunables::LMR_ONE as f64).round() as i32 - 1024 * (m > 20) as i32;"),
    ("cut-node-not-alternating", R, "beta - alpha0 <= 1 && !cut, None, path)", "beta - alpha0 <= 1 && cut, None, path)"),
    ("iir-with-table-move", R, "        if tt_move.is_none() && depth >= iir_min_depth() { depth -= 1; }", "        if tt_move.is_some() && depth >= iir_min_depth() { depth -= 1; }", 1),
    ("root-lmr-not-verified", R, "if red && v > alpha && !s.stopped()", "if red && false && v > alpha && !s.stopped()"),
    ("aspiration-fail-low-accepted", R, "(best > low && best < high)", "(best > low - 10 && best < high)"),
    # Extensions
    ("ext-check-lost", R, "    if check { depth += 1; }\n", ""),
    ("ext-check-twice-in-singular-test", R, " / 2 - (check as i32)", "/ 2"),
    ("ext-when-not-singular", R, "if v < edge { ext = singular", "if v >= edge { ext = singular"),
    ("ext-from-upper-bound", R, "tt_bound(tt) != Bound::Upper\n", "tt_bound(tt) != Bound::Lower\n"),
    ("ext-budget-off", R, "xs * se_path_plies_x4() < 4 * ply", "xs * 1 < 4 * ply"),
    ("ext-budget-stale-count", R, "let path: Count = if ext > 0 { min(255, xs + ext) } else { xs };", "let path: Count = if ext > 0 { min(255, xs + ext) } else { 0 };"),
    ("ext-multicut-below-beta", R, "else if edge >= beta && beta - alpha <= 1", "else if edge >= beta - 40 && beta - alpha <= 1"),
    ("ext-singular-test-stores", R, "    if ex.is_some() { return ", "    if ex.is_some() && best == -INF { return "),
    # Quiescence
    ("qs-losing-table-capture", R, "if !check && pk.stage == Stage::Tt && !s.see_ge(mv, 0) { continue; }", "if check && pk.stage == Stage::Tt && !s.see_ge(mv, 0) { continue; }"),
    ("qs-stand-pat-not-in-alpha", R, "        alpha = max(alpha, se);\n", ""),
    ("qs-forgets-stand-pat", R, "        best = max(best, se);\n", ""),
    ("qs-window-not-swapped", R, "quiescence(s, ply + 1, -beta, -alpha, Some(mv)", "quiescence(s, ply + 1, -beta, -alpha + 1, Some(mv)"),
    ("qs-captures-only-in-check", RT, "let captures = wanted == Wanted::Captures || wanted == Wanted::ProbCut;", "let captures = wanted != Wanted::All;"),
    # Move picker
    ("pick-table-move-unchecked", S, "        if crate::emit::split_tactical(moves, &mut b.unscored_quiets, them, tt_move) {\n", "        if crate::emit::split_tactical(moves, &mut b.unscored_quiets, them, tt_move) || true {\n"),
    ("pick-drops-equal-captures", S, "see_score >= 0, e, e);", "see_score > 0, e, e);"),
    ("pick-forgets-bad-captures", S, "take_best(&mut self.bufs.bad_captures).map(|mv| (mv, Stage::BadCapture))", "take_best(&mut self.bufs.bad_captures).filter(|_| false).map(|mv| (mv, Stage::BadCapture))"),
    # History and correction
    ("hist-malus-is-bonus", R, "thr, -malus, -(malus", "thr, malus, -(malus"),
    ("hist-capture-malus-lost", R, "-(bonus * capture_history_malus_pct() / 100)", "bonus * capture_history_malus_pct() / 100"),
    ("hist-killers-both-same", RT, "if k[0] != Some(mv) {", "if true {"),
    ("hist-counter-wrong-side", RT, "self.engine.counter_moves[color_index(self.board.side_to_move)][p.from()", "self.engine.counter_moves[color_index(self.board.side_to_move.opposite())][p.from()"),
    ("corr-residual-sign", S, "engine.corr.update(idx, depth.into(), best - corr_eval);", "engine.corr.update(idx, depth.into(), corr_eval - best);"),
    ("corr-uninformative-bound", R, "!(bound == Bound::Lower && best <= eval)", "!(bound == Bound::Lower && best >= eval)"),
    ("corr-other-side", S, "            stm: color_index(board.side_to_move),\n            slots", "            stm: 0,\n            slots"),
    ("eval-grows-with-clock", R, "raw * (div - min(clock, 100)) / div", "raw * (div + min(clock, 100)) / div"),
    ("new-game-keeps-correction", M, "        self.corr.clear();\n", ""),
    # Limits, stopping, threads
    ("stop-node-limit-off-by-one", S, "        if self.nodes >= self.node_limit {", "        if self.nodes > self.node_limit {"),
    ("stop-deadline-ignored", S, "                if Instant::now() >= dl {", "                if Instant::now() < dl {"),
    ("stop-soft-limit-ignored", RT, "soft_ms.is_some_and(|soft| elapsed", "soft_ms.is_some_and(|soft| false && elapsed"),
    ("stop-placeholder-stored", R, "        if s.stopped() { return 0; }\n        if v > best { best = v; best_move = Some(mv); }\n        if v > alpha { alpha = v; }\n        if alpha >= beta", "        if v > best { best = v; best_move = Some(mv); }\n        if v > alpha { alpha = v; }\n        if alpha >= beta"),
    ("stop-placeholder-stored-qs", R, "        if s.stopped() { return 0; }\n        if v >= beta {\n", "        if v >= beta {\n"),
    ("stop-unfinished-iteration-used", R, "        if s.stopped() { return 0; }\n        let best_move: Option<Move> = s.window_move();", "        let best_move: Option<Move> = s.window_move();"),
    ("smp-helpers-not-stopped", S, "        smp.stop.load(Ordering::Relaxed) || total >= smp.node_limit", "        total >= smp.node_limit"),
    ("smp-node-limit-per-thread", S, "        smp.stop.load(Ordering::Relaxed) || total >= smp.node_limit", "        smp.stop.load(Ordering::Relaxed) || total >= smp.node_limit.saturating_mul(8)"),
    ("smp-restricted-root-lost", S, "    search.restricted_root = restricted_root;\n", ""),
]


def score_from_tt_fault(text):
    """score_from_tt adds where it should subtract: the same lines as score_to_tt, so found by function."""
    at = text.index("fn score_from_tt(")
    head, body = text[:at], text[at:]
    assert "score - ply as i32" in body
    return head + body.replace("score - ply as i32", "score + ply as i32", 1)


def plant(text, fault):
    name, _, old, new = fault[:4]
    if name == "tt-mate-load-sign":
        return score_from_tt_fault(text)
    # The recorder calls and the tests repeat parts of the search: look before the tests only.
    end = text.find("#[cfg(test)]\nmod tests")
    head, tail = (text, "") if end < 0 else (text[:end], text[end:])
    parts = head.split(old)
    if len(fault) > 4:
        if len(parts) - 1 <= fault[4]:
            return None
        k = fault[4] + 1
        return old.join(parts[:k]) + new + old.join(parts[k:]) + tail
    return new.join(parts) + tail if len(parts) == 2 else None


MIN_FREE_MB = 0
PREFIX = []


def wait_for_memory():
    """On a shared machine: hold the next step until enough memory is free (Linux only)."""
    while MIN_FREE_MB and int(re.search(r"MemAvailable:\s*(\d+)", Path("/proc/meminfo").read_text())[1]) < MIN_FREE_MB * 1024:
        time.sleep(20)


def run(cmd, env, cwd, timeout):
    """(exit code, output), or (None, output) on a timeout. A SIGKILL is the system short of memory, no verdict: again."""
    while True:
        wait_for_memory()
        try:
            p = subprocess.run([*PREFIX, *cmd], env=env, cwd=cwd, capture_output=True, text=True, timeout=timeout)
        except subprocess.TimeoutExpired as e:
            return None, (e.stdout or b"").decode(errors="replace")
        if p.returncode != -9 and "signal: 9" not in p.stderr:
            return p.returncode, p.stdout + p.stderr
        print("  (killed from outside, again in a minute)", flush=True)
        time.sleep(60)


def verdict(binary, args, cwd, timeout):
    code, out = run([binary, *args], None, cwd, timeout)
    failed = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M)))
    if code == 0:
        return False, "MISSED"
    if code is None:
        return True, "CAUGHT (hang)"
    first = failed[0].split("::")[-1] if failed else f"exit {code}"
    return True, f"CAUGHT by {max(len(failed), 1)}: {first}"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("words", nargs="*")
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--work", type=Path, default=ROOT / "target" / "faults")
    ap.add_argument("--threads", default="2", help="test threads (default 2)")
    ap.add_argument("--timeout", type=float, default=240, help="seconds for one run of the tests")
    ap.add_argument("--groups", default="intents,today,others", help="which tests to run (default all three)")
    ap.add_argument("--prefix", default="", help='put before every build and test run, such as "nice -n 19"')
    ap.add_argument("--min-free-mb", type=int, default=0, help="wait before each step until this much memory is free")
    a = ap.parse_args()
    global MIN_FREE_MB, PREFIX
    MIN_FREE_MB, PREFIX = a.min_free_mb, a.prefix.split()
    faults = [f for f in FAULTS if not a.words or any(w in f[0] for w in a.words)]
    if a.list:
        print("\n".join(f[0] for f in faults))
        return 0

    a.work.mkdir(parents=True, exist_ok=True)
    for part in ("src", "net", "scripts"):
        shutil.rmtree(a.work / part, ignore_errors=True)
        shutil.copytree(ROOT / part, a.work / part)
    for f in ROOT.glob("Cargo.*"):
        shutil.copy(f, a.work)
    env = {**os.environ, "CARGO_TARGET_DIR": str(a.work / "target"), "CARGO_PROFILE_RELEASE_LTO": "off",
           "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "64", "CARGO_INCREMENTAL": "1"}
    build = ["cargo", "test", "--release", "--no-run", "--bin", "rustduck"]
    totals = {"intents": 0, "today": 0, "others": 0, "any": 0}
    planted = 0
    for fault in [("none", S, "", "")] + faults:
        name, file = fault[:2]
        path = a.work / "src" / file
        good = (ROOT / "src" / file).read_text()
        bad = good if name == "none" else plant(good, fault)
        if bad is None:
            print(f"{name:34} STALE", flush=True)
            continue
        path.write_text(bad)
        code, out = run(build, env, a.work, 1800)
        path.write_text(good)
        found = re.search(r"Executable.*\((.*)\)", out)
        if code != 0 or not found:
            print(f"{name:34} DOES NOT BUILD\n{out[-1500:]}", flush=True)
            continue
        binary = str((a.work / found[1]).resolve())
        threads = ["--test-threads", a.threads]
        skip = [w for m in ("rules::", "nnue", "syzygy", "datagen") for w in ("--skip", m)]
        groups = {"intents": ["rules::"], "today": ["--ignored", "rules::today::"], "others": skip}
        results = {g: verdict(binary, [*groups[g], *threads], a.work, a.timeout) for g in a.groups.split(",")}
        if name == "none":
            if any(caught for caught, _ in results.values()):
                print(f"The tests fail without a fault: {results}")
                return 1
            continue
        for k, (group, (_, text)) in enumerate(results.items()):
            print(f"{'' if k else name:34} {group:8}{text}", flush=True)
        planted += 1
        for group, (caught, _) in results.items():
            totals[group] += caught
        totals["any"] += any(caught for caught, _ in results.values())
    print(f"{planted} faults, caught by: " + ", ".join(f"{g} {n}" for g, n in totals.items()))
    return 0


if __name__ == "__main__":
    sys.exit(main())
