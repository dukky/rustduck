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
S, TT, CY, M = "search.rs", "tt.rs", "cycle.rs", "main.rs"

# (area-name, file, text, replacement[, which occurrence, from 0, when it occurs more than once])
FAULTS = [
    # Transposition table and mate distance
    ("tt-lower-cut-wrong-way", S, "Bound::Lower if tt_score >= beta && entry", "Bound::Lower if tt_score <= beta && entry", 0),
    ("tt-upper-cut-off-by-one", S, "Bound::Upper if tt_score <= alpha && entry", "Bound::Upper if tt_score <= alpha + 1 && entry", 0),
    ("tt-cut-at-pv", S, "if excluded.is_none() && !pv_node && entry.depth", "if excluded.is_none() && entry.depth"),
    ("tt-depth-one-short", S, "entry.depth as i32 >= needed", "entry.depth as i32 + 1 >= needed"),
    ("tt-moveless-entry-refused", S, "let needed = if iir { depth - 1 } else { depth };", "let needed = if iir { depth } else { depth };"),
    ("tt-cut-in-singular-test", S, "if excluded.is_none() && !pv_node && entry.depth", "if !pv_node && entry.depth"),
    ("tt-mate-load-sign", TT, None, None),
    ("tt-mate-store-without-ply", S, ".store_at(board.halfmove_clock, key, depth, score_to_tt(best, ply), raw_static_eval, bound, tt_best, tt_pv);",
     ".store_at(board.halfmove_clock, key, depth, score_to_tt(best, 0), raw_static_eval, bound, tt_best, tt_pv);"),
    ("tt-stores-corrected-eval", S, ".store_at(board.halfmove_clock, key, depth, score_to_tt(best, ply), raw_static_eval, bound, tt_best, tt_pv);",
     ".store_at(board.halfmove_clock, key, depth, score_to_tt(best, ply), corr_eval, bound, tt_best, tt_pv);"),
    ("tt-exact-for-fail-low", S, "    let bound = if best <= alpha_orig {\n        Bound::Upper", "    let bound = if best < alpha_orig {\n        Bound::Upper"),
    ("tt-bound-after-alpha-moved", S, "    let bound = if best <= alpha_orig {\n        Bound::Upper", "    let bound = if best <= alpha {\n        Bound::Upper"),
    ("tt-fail-low-stores-move", S, "let tt_best = if bound == Bound::Upper { None } else { best_move };\n    engine", "let tt_best = best_move;\n    engine"),
    ("tt-refine-directions-swapped", S, "Bound::Lower => se = se.max(tt_score)", "Bound::Lower => se = se.min(tt_score)"),
    ("tt-restricted-root-stored", S, "    if !search.restricted_root {\n        engine.tt.store", "    if true {\n        engine.tt.store"),
    ("tt-qs-exact-for-fail-low", S, "let bound = if best <= alpha_orig { Bound::Upper } else { Bound::Exact };", "let bound = if best <= alpha { Bound::Upper } else { Bound::Exact };"),
    ("mate-distance-off-by-one", S, "let mate_high = MATE_SCORE - ply as i32 - 1;", "let mate_high = MATE_SCORE - ply as i32 - 3;"),
    ("mate-at-wrong-ply", S, "        if in_check {\n            return -MATE_SCORE + ply as i32;", "        if in_check {\n            return -MATE_SCORE + ply as i32 + 1;", 0),
    # Draws
    ("draw-stalemate-is-mate", S, "            return -MATE_SCORE + ply as i32;\n        }\n        return 0;", "            return -MATE_SCORE + ply as i32;\n        }\n        return -MATE_SCORE + ply as i32;"),
    ("draw-fifty-one-late", S, "    if board.halfmove_clock >= 100 {\n        return fifty", "    if board.halfmove_clock > 100 {\n        return fifty"),
    ("draw-last-halfmove-ignored", S, "    if board.halfmove_clock == 99 {\n        match", "    if board.halfmove_clock == 990 {\n        match"),
    ("draw-last-halfmove-ignored-qs", S, "        if board.halfmove_clock == 99 {\n            match", "        if board.halfmove_clock == 990 {\n            match"),
    ("draw-last-halfmove-misses-mate", S, "            return LastHalfmove::Settled(MATE_SCORE - ply as i32 - 1);", "            return LastHalfmove::Settled(0);"),
    ("draw-last-halfmove-forgets-pawns", S, "            plays_on = true;\n", ""),
    ("draw-near-fifty-score-stored", TT, "clock >= SCORE_CLOCK && score.abs()", "clock >= 1000 && score.abs()"),
    ("draw-near-fifty-score-used", TT, "            return clock < SCORE_CLOCK;", "            return true;"),
    ("draw-fifty-before-mate-qs", S, "            return fifty_move_score(board, ply);", "            return 0;"),
    ("draw-repetition-wrong-side", S, "let mut idx = rep_stack.len() - 3;", "let mut idx = rep_stack.len() - 2;"),
    ("draw-repetition-not-in-qs", S, "        if is_repetition(rep_stack, key, board.halfmove_clock) {\n            return 0;\n        }\n        // ply > 0",
     "        // ply > 0"),
    ("draw-cycle-floor-lost", S, "    .max(floor)\n}", "    .max(floor.min(-INF))\n}"),
    ("draw-cycle-excluded-move-counts", S, ".is_none_or(|mv| crate::cycle::upcoming_repetition_except(board, rep_stack, key, max_back, mv))", ".is_none_or(|_| true)"),
    ("draw-cycle-behind-null-move", S, "let max_back = rep_stack.len() - 1 - search.null_idx;", "let max_back = rep_stack.len() - 1;"),
    ("draw-dead-material-qs", S, "if ply > 0 && is_insufficient_material(board) {", "if ply == 0 && is_insufficient_material(board) {"),
    # Null move
    ("null-twice", S, "                None,\n                false,\n                None,\n                !cut_node,", "                None,\n                true,\n                None,\n                !cut_node,"),
    ("null-with-pawns-only", S, "if has_non_pawn && static_eval", "if static_eval"),
    ("null-below-beta", S, "se >= beta + crate::tunables::nmp_eval_margin()", "se >= beta - 60 - crate::tunables::nmp_eval_margin()"),
    ("null-returns-mate", S, "return if score >= MATE_SCORE - MAX_PLY as i32 { beta } else { score };", "return score;"),
    ("null-keeps-en-passant-off", S, "            board.en_passant = old_ep;\n", ""),
    ("null-clock-not-restored", S, "            board.halfmove_clock = old_halfmove;\n", ""),
    ("null-mark-left-behind", S, "            search.null_idx = null_idx_before;\n", ""),
    ("null-in-singular-test", S, "if allow_null && excluded.is_none() && depth >= 3", "if allow_null | excluded.is_some() && depth >= 3"),
    # Pruning
    ("prune-lmp-in-check", S, "            && !prune_exempt\n            && !in_check\n            && beta - alpha <= 1\n            && depth <= 3",
     "            && !prune_exempt\n            && beta - alpha <= 1\n            && depth <= 3"),
    ("prune-lmp-at-pv", S, "            && !in_check\n            && beta - alpha <= 1\n            && depth <= 3", "            && !in_check\n            && depth <= 3"),
    ("prune-lmp-while-mated", S, "            && depth <= 3\n            && best > -(MATE_SCORE - 1000)\n", "            && depth <= 3\n"),
    ("prune-futility-first-move", S, "            && depth <= crate::tunables::futility_max_depth()\n            && idx > 0\n", "            && depth <= crate::tunables::futility_max_depth()\n"),
    ("prune-killers-not-exempt", S, "            && (Some(mv) == killers[0] || Some(mv) == killers[1] || Some(mv) == counter_move);", "            && Some(mv) == killers[1];"),
    ("prune-futility-skips-checks", S, "                if !ci.gives_check(board, mv) {\n", "                if true || !ci.gives_check(board, mv) {\n"),
    ("prune-futility-bulk-skips-checks", S, " || m == excluded || ci.gives_check(board, mv)\n", " || m == excluded\n"),
    ("prune-futility-bound-not-raised", S, "                    best = best.max(futility_value);\n", ""),
    ("prune-futility-margin-sign", S, "se + crate::tunables::futility_base() + engine.search_params.futility_margin_d1 * depth / 2 + history_margin",
     "se - 200 - engine.search_params.futility_margin_d1 * depth / 2 + history_margin"),
    ("prune-see-quiet-in-check", S, "            && !prune_exempt\n            && !in_check\n            && beta - alpha <= 1\n            && idx > 0\n",
     "            && !prune_exempt\n            && beta - alpha <= 1\n            && idx > 0\n"),
    ("prune-see-capture-sign", S, "                -crate::tunables::see_capture_margin() * depth - capture", "                crate::tunables::see_capture_margin() * depth - capture"),
    ("prune-see-capture-at-pv", S, "PieceType::Knight | PieceType::Bishop)))\n            && beta - alpha <= 1\n", "PieceType::Knight | PieceType::Bishop)))\n"),
    ("prune-rfp-hides-mate", S, "            && depth <= RFP_MAX_DEPTH\n            && beta.abs() < MATE_SCORE - 1000\n", "            && depth <= RFP_MAX_DEPTH\n"),
    ("prune-rfp-improving-sign", S, "margin -= margin / 4;", "margin += margin / 4;"),
    ("prune-rfp-in-singular-test", S, "        if excluded.is_none()\n            && beta - alpha <= 1\n            && depth <= RFP_MAX_DEPTH", "        if beta - alpha <= 1\n            && depth <= RFP_MAX_DEPTH"),
    ("prune-razor-at-pv", S, "if excluded.is_none() && beta - alpha <= 1 && depth <= 2 {", "if excluded.is_none() && depth <= 2 {"),
    ("prune-improving-wrong-ply", S, "Some(se) if ply >= 2 && search.static_evals[ply - 2] != NO_EVAL => {\n            se > search.static_evals[ply - 2]",
     "Some(se) if ply >= 2 && search.static_evals[ply - 1] != NO_EVAL => {\n            se > search.static_evals[ply - 1]"),
    ("probcut-without-second-search", S, "if score >= probcut_beta && !search.stop {", "if score >= probcut_beta + 100_000 && !search.stop {"),
    ("probcut-against-plain-beta", S, "                if score >= probcut_beta {\n", "                if score >= beta {\n"),
    # Reductions and re-searches
    ("lmr-in-check", S, "let reduction = if quiet\n                && !in_check\n", "let reduction = if quiet\n"),
    ("lmr-captures", S, "let reduction = if quiet\n                && !in_check\n", "let reduction = if !in_check\n"),
    ("lmr-no-verification", S, "            if reduced && score > alpha && !search.stop {", "            if false && score > alpha && !search.stop {"),
    ("lmr-verified-too-shallow", S, "            if reduced && score > alpha && !search.stop {\n                score = -negamax(\n                    board,\n                    depth - 1,",
     "            if reduced && score > alpha && !search.stop {\n                score = -negamax(\n                    board,\n                    depth - 2,"),
    ("lmr-no-open-window", S, "            if score > alpha && score < beta && !search.stop {", "            if score > alpha + 5 && score < beta && !search.stop {", 1),
    ("lmr-cut-node-sign", S, "r += when(self.cut_node, p.lmr_cut_node_1024);", "r -= when(self.cut_node, p.lmr_cut_node_1024);", 0),
    ("lmr-history-sign", S, "} else if quiet_history > 0 || quiet_continuation > 0 {", "} else if quiet_history < 0 || quiet_continuation < 0 {"),
    ("lmr-improving-inverted", S, "                if !improving {\n", "                if improving {\n"),
    ("lmr-check-sign", S, "r -= crate::tunables::lmr_check_1024();", "r += crate::tunables::lmr_check_1024();", 0),
    ("lmr-former-pv-sign", S, "r -= crate::tunables::tt_pv_lmr_1024();", "r += crate::tunables::tt_pv_lmr_1024();"),
    ("lmr-into-quiescence", S, "r.clamp(0, (depth - 2).max(0))", "r.clamp(0, (depth - 1).max(0))", 0),
    ("lmr-can-extend", S, "r.clamp(0, (depth - 2).max(0))", "r.clamp(-1, (depth - 2).max(0))", 0),
    ("lmr-table-swapped", S, "table[d][m] = (ln_d * ln_m / div + base) as i32;", "table[d][m] = (ln_d * ln_m / div + base) as i32 - (m > 20) as i32;"),
    ("cut-node-not-alternating", S, "                !pv_node && !cut_node,\n", "                !pv_node && cut_node,\n"),
    ("iir-with-table-move", S, "if tt_move.is_none() && depth >= crate::tunables::iir_min_depth() {", "if tt_move.is_some() && depth >= crate::tunables::iir_min_depth() {"),
    ("root-lmr-not-verified", S, "            if reduction > 0 && score > alpha && !search.stop {", "            if reduction > 1 && score > alpha && !search.stop {"),
    ("aspiration-fail-low-accepted", S, "        if result.0 <= alpha {\n", "        if result.0 < alpha - 10 {\n"),
    # Extensions
    ("ext-check-lost", S, "        cold_path();\n        depth += 1;\n", "        cold_path();\n"),
    ("ext-check-twice-in-singular-test", S, "/ 2 - in_check as i32,", "/ 2,"),
    ("ext-when-not-singular", S, "                    if s < singular_beta {", "                    if s >= singular_beta {"),
    ("ext-from-upper-bound", S, "&& matches!(entry.bound, Bound::Lower | Bound::Exact)", "&& matches!(entry.bound, Bound::Upper | Bound::Exact)"),
    ("ext-excluded-not-cleared", S, "                    search.excluded[ply] = None;\n", ""),
    ("ext-budget-off", S, "i32::from(search.se_ext[ply]) * crate::tunables::se_path_plies_x4() < 4 * ply as i32;", "i32::from(search.se_ext[ply]) * 1 < 4 * ply as i32;"),
    ("ext-budget-stale-count", S, "        search.se_ext[ply + 1] = search.se_ext[ply];\n", ""),
    ("ext-multicut-below-beta", S, "} else if singular_beta >= beta && beta - alpha <= 1 {", "} else if singular_beta >= beta - 40 && beta - alpha <= 1 {"),
    ("ext-singular-test-stores", S, "    if excluded.is_some() {\n        // Only", "    if excluded.is_some() && best == -INF {\n        // Only"),
    # Quiescence
    ("qs-stand-pat-in-check", S, "    let corr_idx = (!in_check).then(|| CorrIdx::new(board, prev_move));", "    let corr_idx = Some(CorrIdx::new(board, prev_move));", 1),
    ("qs-losing-table-capture", S, "if !in_check && stage == Stage::Tt && !see_ge(board, mv, 0) {", "if in_check && stage == Stage::Tt && !see_ge(board, mv, 0) {"),
    ("qs-stand-pat-not-in-alpha", S, "        if stand_pat > alpha {\n            alpha = stand_pat;\n        }\n", ""),
    ("qs-forgets-stand-pat", S, "        best = best.max(stand_pat);\n", ""),
    ("qs-window-not-swapped", S, "let score = -quiescence(board, -beta, -alpha, search", "let score = -quiescence(board, -beta, -alpha + 1, search"),
    ("qs-counted-twice", S, "    if handoff.is_none() {\n        search.nodes += 1;\n    }", "    search.nodes += 1;"),
    ("qs-captures-only-in-check", S, "board.generate_legal_moves(!in_check, &mut search.move_buf);", "board.generate_legal_moves(true, &mut search.move_buf);"),
    # Move picker
    ("pick-table-move-unchecked", S, "        if crate::emit::split_tactical(moves, &mut b.unscored_quiets, them, tt_move) {\n", "        if crate::emit::split_tactical(moves, &mut b.unscored_quiets, them, tt_move) || true {\n"),
    ("pick-drops-equal-captures", S, "see_score >= 0, e, e);", "see_score > 0, e, e);"),
    ("pick-forgets-bad-captures", S, "take_best(&mut self.bufs.bad_captures).map(|mv| (mv, Stage::BadCapture))", "take_best(&mut self.bufs.bad_captures).filter(|_| false).map(|mv| (mv, Stage::BadCapture))"),
    # History and correction
    ("hist-malus-is-bonus", S, "apply_history_delta(engine, side, threats, tried, -malus);", "apply_history_delta(engine, side, threats, tried, malus);"),
    ("hist-capture-malus-lost", S, "apply_capture_history_delta(engine, side, board, tried, -cap_malus);", "apply_capture_history_delta(engine, side, board, tried, cap_malus);"),
    ("hist-killers-both-same", S, "                if search.killers[ply][0] != Some(mv) {\n", "                if true {\n"),
    ("hist-counter-wrong-side", S, "engine.counter_moves[color_index(side)][prev.from() as usize][prev.to() as usize] =", "engine.counter_moves[color_index(side.opposite())][prev.from() as usize][prev.to() as usize] ="),
    ("corr-residual-sign", S, "engine.corr.update(idx, depth, best - corr_eval);", "engine.corr.update(idx, depth, corr_eval - best);"),
    ("corr-uninformative-bound", S, "Bound::Lower if best <= corr_eval => return,", "Bound::Lower if best >= corr_eval => return,"),
    ("corr-other-side", S, "            stm: color_index(board.side_to_move),\n            slots", "            stm: 0,\n            slots"),
    ("eval-grows-with-clock", S, "raw * (p.rule50_div - clock) / p.rule50_div", "raw * (p.rule50_div + clock) / p.rule50_div"),
    ("new-game-keeps-correction", M, "        self.corr.clear();\n", ""),
    # Limits, stopping, threads
    ("stop-node-limit-off-by-one", S, "        if self.nodes >= self.node_limit && ", "        if self.nodes > self.node_limit && "),
    ("stop-deadline-ignored", S, "                if Instant::now() >= dl {", "                if Instant::now() < dl {"),
    ("stop-soft-limit-ignored", S, "                if elapsed >= target {", "                if false && elapsed >= target {"),
    ("stop-placeholder-stored", S, "        if search.stop {\n            cold_path();\n            return 0;\n        }\n\n        if score > best {", "        if score > best {"),
    ("stop-placeholder-stored-qs", S, "        if search.stop {\n            cold_path();\n            return 0;\n        }\n\n        if score >= beta {", "        if score >= beta {"),
    ("stop-unfinished-iteration-used", S, "            if !completed {\n                break;\n            }\n\n            let prev_score", "            let prev_score"),
    ("smp-helpers-not-stopped", S, "        self.smp.as_ref().unwrap().stop.load(Ordering::Relaxed)\n", "        false\n"),
    ("smp-node-limit-per-thread", S, "        search.node_limit = 0; // every", "        search.node_limit = u64::MAX; // every"),
    ("smp-main-thread-gets-no-share", S, "            search.node_limit = smp.reserve_main();", "            search.node_limit = 0;"),
    ("root-work-of-promotions-shared", S, "search.root_nodes.iter_mut().find(|n| n.0 == mv)", "search.root_nodes.iter_mut().find(|n| (n.0.from(), n.0.to()) == (mv.from(), mv.to()))"),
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
