//! What the search does today, rule by rule. **Not a gate:** a new idea may
//! change any of these, so they are ignored by default and CI only reports
//! them. What must hold whatever the search does is in `search_rules.rs`.
//!
//! ```text
//! cargo test --release --bin rustduck -- --ignored rules::today
//! ```
//!
//! A failure prints "RULE CHANGED:" and the rule in a sentence. If the change
//! was meant and is merged, rewrite or delete the test and its sentence.

use super::*;

/// Says which rule a failing test describes.
struct Rule(&'static str);

impl Drop for Rule {
    fn drop(&mut self) {
        if thread::panicking() {
            println!("RULE CHANGED: {}", self.0);
        }
    }
}

// ---- Transposition table ---------------------------------------------------

#[test]
#[ignore = "describes today's search rule"]
fn a_table_score_that_decides_the_window_cuts_at_once() {
    let _rule = Rule("A table score is returned at once when its bound decides the null window.");
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let best = rig.legal()[0];
        for (bound, window, cuts) in [
            (Bound::Exact, TOLD + 50, true),
            (Bound::Exact, TOLD - 50, true),
            (Bound::Lower, TOLD, true),
            (Bound::Lower, TOLD + 1, false),
            (Bound::Upper, TOLD + 1, true),
            (Bound::Upper, TOLD, false),
        ] {
            rig.store(3, TOLD, 2, bound, Some(best), false);
            let score = rig.negamax(3, window - 1, window, 2);
            assert!(!cuts || score == TOLD, "negamax gave {score} with beta {window}");
            assert!(cuts || rig.search.nodes > 1, "negamax cut with beta {window}");
            rig.search = Search::new(None);
            rig.store(0, TOLD, 2, bound, None, false);
            let nodes = record(|| {
                rig.quiescence(window - 1, window, 2);
            });
            assert_eq!(cuts, nodes[0].score == TOLD && nodes.len() == 1, "quiescence with beta {window}");
            rig.search = Search::new(None);
        }
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_table_score_from_a_shallower_search_does_not_cut() {
    let _rule = Rule("A table score cuts only from at least the depth the node would search.");
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        // With and without a check: the extension counts as depth.
        for (fen, depth) in [(QUIET, 5), ("4k3/8/8/8/4q3/8/PP6/R3K2R w - - 0 1", 5)] {
            rig.set(fen);
            let best = rig.legal()[0];
            let check = rig.board.is_in_check(rig.board.side_to_move) as i32;
            let mut cuts = |stored: i32| {
                // An upper bound: a good one would let the static eval cut.
                rig.store(stored, TOLD, 2, Bound::Upper, Some(best), false);
                rig.search = Search::new(None);
                rig.negamax(depth, TOLD, TOLD + 1, 2);
                rig.search.nodes == 1
            };
            assert!(cuts(depth + check), "{fen}");
            assert!(!cuts(depth + check - 1), "{fen}");
        }
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_node_on_the_principal_variation_is_searched_whatever_the_table_says() {
    let _rule = Rule("A node on the principal variation never takes its score from the table.");
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let best = rig.legal()[0];
        rig.store(9, TOLD, 2, Bound::Exact, Some(best), true);
        assert_ne!(rig.negamax(3, -INF, INF, 2), TOLD);
    });
}

/// A node searches one ply less without a table move, so it must accept the
/// moveless entry such a search leaves, or it repeats it for ever.
#[test]
#[ignore = "describes today's search rule"]
fn an_entry_this_node_would_leave_itself_is_accepted() {
    let _rule = Rule("A moveless entry one ply shallower is enough where the node would reduce itself by that ply.");
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        // Above every fail-low prune, so that the node searches its moves.
        let depth = crate::tunables::iir_min_depth().max(6);
        let alpha = rig.static_eval() + 3000;
        rig.negamax(depth, alpha, alpha + 1, 2);
        rig.search = Search::new(None);
        rig.negamax(depth, alpha, alpha + 1, 2);
        assert_eq!(rig.search.nodes, 1);
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_cutoff_stores_its_move_and_a_fail_low_stores_none() {
    let _rule = Rule("A cutoff stores its move; a fail-low stores none and keeps the older one.");
    let (mut cutoffs, mut fail_lows) = (0, 0);
    every_node(|t, id, n| {
        let Some(e) = n.left.filter(|e| !same_entry(n.entry, Some(*e))) else { return false };
        let p = t.parts(id);
        if n.kind == Kind::Quiescence || p.tried.is_empty() || n.excluded.is_some() || n.score == 0 {
            return false;
        }
        if n.score >= n.beta {
            assert_eq!(e.best, Some(p.tried.last().unwrap().mv), "{}", t.at(id));
            cutoffs += 1;
        } else if n.score <= n.alpha {
            // The slot may keep the move it had: that one was proven once.
            assert!(e.best == n.entry.and_then(|e| e.best), "{}", t.at(id));
            fail_lows += 1;
        }
        true
    });
    assert!(cutoffs > 0 && fail_lows > 0);
}

#[test]
#[ignore = "describes today's search rule"]
fn a_root_that_fails_low_keeps_the_stored_move() {
    let _rule = Rule("A root search that fails low keeps the stored move.");
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let mut moves = rig.legal();
        let (score, best, _) = rig.root(4, -INF, INF, &mut moves);
        rig.root(5, score + 500, score + 550, &mut moves);
        let entry = rig.engine.tt.probe(rig.key()).unwrap();
        assert!(entry.bound == Bound::Upper && entry.best == best);
    });
}

// ---- Mate distance ---------------------------------------------------------

#[test]
#[ignore = "describes today's search rule"]
fn no_node_looks_for_a_longer_mate_than_the_one_already_found() {
    let _rule = Rule("A node stops when a shorter mate is known already (mate-distance pruning).");
    let check = |t: &Tree, id: usize, n: &Node| {
        if n.kind != Kind::Main || n.children.is_empty() {
            return false;
        }
        assert!(n.alpha < -mated(n.ply + 1) && n.beta > mated(n.ply), "{}", t.at(id));
        n.alpha > MATE_NEAR || n.beta < -MATE_NEAR
    };
    every_node_of(
        &[big_stack(|| {
            let mut rig = Rig::new("7k/8/5K2/8/8/8/8/R7 w - - 0 1");
            Tree { name: "a mate".into(), nodes: record(|| rig.deepen(9)) }
        })],
        check,
    );
    every_node(|t, id, n| {
        check(t, id, n);
        true
    });
}

/// Far above beta is no reason to stop when beta itself says "we are mated".
#[test]
#[ignore = "describes today's search rule"]
fn a_static_eval_never_refutes_a_mate() {
    let _rule = Rule("Reverse futility is off when beta is near a mate.");
    big_stack(|| {
        // Black is mated on the next move but far from it by its static eval.
        let mut rig = Rig::new("k6n/8/8/8/8/8/1R6/2R4K b - - 0 1");
        // Passing (switched off below) and the move count may hide the mate.
        let p = &mut rig.engine.search_params;
        [p.lmp_limit_d1, p.lmp_limit_d2, p.lmp_limit_d3] = [usize::MAX; 3];
        for depth in 5..=RFP_MAX_DEPTH {
            rig.set("k6n/8/8/8/8/8/1R6/2R4K b - - 0 1");
            let alpha = mated(2 + 6);
            let key = rig.key();
            let score = super::negamax(
                &mut rig.board, depth, alpha, alpha + 1, 2, &mut rig.search, &mut rig.engine, &mut rig.path, key, None,
                false, None, false,
            );
            assert!(score <= alpha, "depth {depth}: {score}");
        }
    });
}

// ---- Null move -------------------------------------------------------------

#[test]
#[ignore = "describes today's search rule"]
fn a_null_move_is_never_followed_by_a_null_move() {
    let _rule = Rule("A null move is never followed by a null move.");
    every_node(|t, id, n| {
        let passes = n.kind == Kind::Main && t.parts(id).null.is_some();
        assert!(!passes || (n.prev.is_some() && n.allow_null), "{}", t.at(id));
        passes
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn passing_is_tried_only_where_it_could_hold() {
    let _rule = Rule("Passing is tried only at null-window nodes out of check, with a piece and the eval at beta or above.");
    every_node(|t, id, n| {
        if n.kind != Kind::Main || t.parts(id).null.is_none() {
            return false;
        }
        let side = color_index(n.position.side);
        let pieces = n.position.board().bb.pieces[side];
        assert!(pieces[1] | pieces[2] | pieces[3] | pieces[4] != 0, "zugzwang: {}", t.at(id));
        assert!(!n.in_check && null_window(n) && n.excluded.is_none(), "{}", t.at(id));
        assert!(n.static_eval >= n.beta, "{}", t.at(id));
        true
    });
}

// ---- Pruning ---------------------------------------------------------------

/// The same without the move-count prune, which skips any quiet at all.
fn trees_without_move_count_prune() -> &'static [Tree] {
    static TREES: OnceLock<Vec<Tree>> = OnceLock::new();
    TREES.get_or_init(|| {
        big_stack(|| {
            grow(|rig| {
                let p = &mut rig.engine.search_params;
                [p.lmp_limit_d1, p.lmp_limit_d2, p.lmp_limit_d3] = [usize::MAX; 3];
            })
        })
    })
}

/// Nodes that went through their moves without a cutoff, with what they tried.
fn exhausted(t: &Tree, id: usize, n: &Node) -> Option<Parts> {
    if n.kind == Kind::Quiescence || n.fails_high() {
        return None;
    }
    Some(t.parts(id)).filter(|p| !p.tried.is_empty())
}

fn skipped(n: &Node, p: &Parts) -> Vec<Move> {
    n.position.legal().into_iter().filter(|&mv| Some(mv) != n.excluded && !p.tried.iter().any(|t| t.mv == mv)).collect()
}

#[test]
#[ignore = "describes today's search rule"]
fn no_move_is_pruned_in_check_or_on_the_principal_variation() {
    let _rule = Rule("No move is pruned in check or on the principal variation.");
    let (mut checks, mut open) = (0, 0);
    every_node(|t, id, n| {
        // One centipawn below beta the rest of the window is a null window.
        if !n.in_check && n.window().1 - n.score <= 1 {
            return false;
        }
        if !n.in_check && null_window(n) {
            return false;
        }
        let Some(p) = exhausted(t, id, n) else { return false };
        assert!(skipped(n, &p).is_empty(), "{}", t.at(id));
        checks += n.in_check as usize;
        open += !null_window(n) as usize;
        true
    });
    assert!(checks > 0 && open > 0);
}

#[test]
#[ignore = "describes today's search rule"]
fn captures_alone_never_settle_a_node_on_the_principal_variation() {
    let _rule = Rule("A node on the principal variation is not razored.");
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let eval = rig.static_eval();
        for depth in 1..=3 {
            rig.set(QUIET);
            let nodes = record(|| {
                rig.negamax(depth, eval + 3000, eval + 3100, 2);
            });
            assert!(nodes.iter().all(|n| !(n.handoff && n.ply == 2)), "depth {depth}");
        }
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_killer_or_counter_move_is_never_pruned() {
    let _rule = Rule("Killers and the counter move are exempt from pruning.");
    every_node(|t, id, n| {
        if n.kind != Kind::Main {
            return false;
        }
        let Some(p) = exhausted(t, id, n) else { return false };
        // The singular test and passing may set new ones before the moves.
        if p.null.is_some() || p.verification.is_some() || !p.probcut.is_empty() {
            return false;
        }
        let kept = [n.killers[0], n.killers[1], n.counter];
        let skipped = skipped(n, &p);
        let board = n.position.board();
        for mv in &skipped {
            assert!(is_tactical_move(&board, *mv) || !kept.contains(&Some(*mv)), "{} skipped: {}", move_to_uci(*mv), t.at(id));
        }
        !skipped.is_empty() && kept.iter().flatten().any(|k| p.tried.iter().any(|t| t.mv == *k))
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_capture_or_queen_promotion_that_loses_nothing_is_never_pruned() {
    let _rule = Rule("A capture or queen promotion that loses nothing is never pruned.");
    every_node(|t, id, n| {
        let Some(p) = exhausted(t, id, n) else { return false };
        let board = n.position.board();
        for mv in skipped(n, &p) {
            assert!(!is_tactical_move(&board, mv) || see(&board, mv) < 0, "{} skipped: {}", move_to_uci(mv), t.at(id));
        }
        p.tried.iter().any(|t| is_tactical_move(&board, t.mv))
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_capture_that_loses_little_for_the_depth_is_still_tried() {
    let _rule = Rule("A capture that loses little for the depth is still tried.");
    every_node(|t, id, n| {
        if n.kind != Kind::Main || !null_window(n) || n.in_check || n.score.abs() > MATE_NEAR {
            return false;
        }
        let p = t.parts(id);
        if p.tried.len() < 2 || !(2..=crate::tunables::see_capture_max_depth()).contains(&t.move_depth(id, &p)) {
            return false;
        }
        let board = n.position.board();
        p.tried[1..].iter().any(|m| is_capture_move(&board, m.mv) && see(&board, m.mv) < 0)
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_sound_quiet_is_skipped_only_when_the_eval_is_below_alpha_and_it_gives_no_check() {
    let _rule = Rule("Apart from the move count, a sound quiet is skipped only when the eval is below alpha and it gives no check.");
    let (mut futile, mut checks) = (0, 0);
    every_node_of(trees_without_move_count_prune(), |t, id, n| {
        let Some(p) = exhausted(t, id, n) else { return false };
        let board = n.position.board();
        let info = CheckInfo::new(&board);
        checks += p.tried.iter().any(|t| info.gives_check(&board, t.mv)) as usize;
        for mv in skipped(n, &p) {
            if is_tactical_move(&board, mv) || see(&board, mv) < 0 {
                continue;
            }
            // (Alpha may have risen to one below beta: a null window again.)
            assert!(n.static_eval <= n.alpha.max(n.score), "{} skipped: {}", move_to_uci(mv), t.at(id));
            assert!(!info.gives_check(&board, mv), "check {} skipped: {}", move_to_uci(mv), t.at(id));
            // The move might have reached the eval plus the margin.
            assert!(n.score >= n.static_eval, "bound below the skipped {}: {}", move_to_uci(mv), t.at(id));
            futile += 1;
        }
        true
    });
    assert!(futile > 0 && checks > 0);
}

#[test]
#[ignore = "describes today's search rule"]
fn a_shallow_node_far_above_beta_fails_high_and_sooner_when_improving() {
    let _rule = Rule("A shallow node far above beta fails high at once, and sooner when the eval is improving.");
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let eval = rig.static_eval();
        // The least distance above beta at which nothing is searched.
        let mut margin = |depth, before: i32| {
            let mut at_once = |above: i32| {
                rig.set(QUIET);
                (rig.search.static_evals[1], rig.search.static_evals[2], rig.search.static_evals[3]) = (-before, before, -before);
                let beta = eval - above;
                let score = rig.negamax(depth, beta - 1, beta, 4);
                assert!(rig.search.nodes > 1 || score >= beta);
                rig.search.nodes == 1
            };
            assert!(at_once(5000) && !at_once(-50));
            let (mut searched, mut pruned) = (-50, 5000);
            while pruned - searched > 1 {
                let mid = (pruned + searched) / 2;
                *(if at_once(mid) { &mut pruned } else { &mut searched }) = mid;
            }
            pruned
        };
        for depth in 1..=RFP_MAX_DEPTH {
            let (improving, not) = (margin(depth, eval - 100), margin(depth, eval + 100));
            assert!(0 <= improving && improving < not, "depth {depth}: {improving} and {not}");
        }
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_probcut_needs_a_move_that_beats_the_raised_bound_twice() {
    let _rule = Rule("ProbCut needs a move that beats the raised bound in quiescence and in a reduced search.");
    let mut cuts = 0;
    every_node(|t, id, n| {
        let p = if n.kind == Kind::Main { t.parts(id) } else { return false };
        if p.probcut.is_empty() {
            return false;
        }
        assert!(!n.in_check && null_window(n) && n.excluded.is_none(), "{}", t.at(id));
        for &(first, second) in &p.probcut {
            let raised = -t.nodes[first].alpha;
            assert!(raised > n.beta && null_window(&t.nodes[first]), "{}", t.at(id));
            let Some(second) = second.map(|s| &t.nodes[s]) else { continue };
            assert_eq!((second.alpha, second.beta), (-raised, 1 - raised), "{}", t.at(id));
            if -second.score >= raised {
                assert!(p.tried.is_empty() && n.score >= raised, "{}", t.at(id));
                cuts += 1;
            }
        }
        // Ended without one of its own moves: a ProbCut move was good enough
        // (unless the singular test ended it, a rule of its own).
        if p.tried.is_empty() && p.verification.is_none() {
            let last = p.probcut.last().unwrap();
            assert!(last.1.is_some_and(|s| -t.nodes[s].score >= -t.nodes[last.0].alpha), "{}", t.at(id));
        }
        true
    });
    assert!(cuts > 0);
}

// ---- Reductions and re-searches --------------------------------------------

#[test]
#[ignore = "describes today's search rule"]
fn a_node_without_a_table_move_is_searched_less_deeply() {
    let _rule = Rule("Only a node without a table move is searched a ply less, from the depth set for it.");
    every_node(|t, id, n| {
        let p = if n.kind == Kind::Main { t.parts(id) } else { return false };
        if p.tried.is_empty() || n.excluded.is_some() {
            return false;
        }
        let (full, used) = (n.depth + n.in_check as i32, t.move_depth(id, &p));
        let unknown = n.entry.and_then(|e| e.best).is_none();
        if unknown && full >= crate::tunables::iir_min_depth() {
            assert!(used < full, "{}", t.at(id));
            return true;
        }
        assert_eq!(used, full, "{}", t.at(id));
        false
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn only_late_quiets_out_of_check_are_reduced_and_never_into_quiescence() {
    let _rule = Rule("Only late quiets out of check are reduced, and never into quiescence.");
    every_node(|t, id, n| {
        let p = t.parts(id);
        if n.kind == Kind::Quiescence || p.tried.is_empty() {
            return false;
        }
        let depth = t.move_depth(id, &p);
        let board = n.position.board();
        let mut reduced = false;
        for (i, tried) in p.tried.iter().enumerate().skip(1) {
            let first = &t.nodes[tried.searches[0]];
            assert!(first.depth < depth, "extended: {} {}", move_to_uci(tried.mv), t.at(id));
            if first.depth < depth - 1 && n.kind == Kind::Main {
                assert!(i > 0 && !n.in_check && !is_tactical_move(&board, tried.mv), "{} {}", move_to_uci(tried.mv), t.at(id));
                assert!(first.depth >= 1, "{} {}", move_to_uci(tried.mv), t.at(id));
                reduced = true;
            }
        }
        reduced
    });
}

/// Reduced, then to full depth, then with the open window: a move takes over
/// only on the last of these that its scores call for.
#[test]
#[ignore = "describes today's search rule"]
fn a_move_raises_alpha_only_after_an_unreduced_search() {
    let _rule = Rule("A reduced move that beats alpha is searched again at exactly the full depth, then with the open window.");
    let (mut verified, mut opened, mut at_root) = (0, 0, 0);
    let mut check = |t: &Tree, id: usize, n: &Node| {
        let p = t.parts(id);
        if n.kind == Kind::Quiescence || p.tried.is_empty() {
            return false;
        }
        let depth = t.move_depth(id, &p);
        let (mut alpha, beta) = n.window();
        // An available repetition lifts alpha to the draw.
        if n.kind == Kind::Main && alpha < 0 && t.nodes[p.tried[0].searches[0]].beta == 0 {
            alpha = 0;
        }
        for (i, tried) in p.tried.iter().enumerate() {
            let runs: Vec<&Node> = tried.searches.iter().map(|&s| &t.nodes[s]).collect();
            let what = || format!("{} at {}", move_to_uci(tried.mv), t.at(id));
            if i == 0 {
                assert_eq!((runs.len(), runs[0].alpha, runs[0].beta), (1, -beta, -alpha), "{}", what());
            } else {
                let mut want = vec![(-alpha - 1, -alpha)];
                let mut k = 0;
                if runs[0].depth < depth - 1 && -runs[0].score > alpha {
                    want.push((-alpha - 1, -alpha));
                    k = 1;
                    verified += 1;
                    at_root += (n.kind == Kind::Root) as usize;
                }
                assert!(runs.len() > k, "not searched again unreduced: {}", what());
                assert!(k == 0 || runs[k].depth == depth - 1, "{}", what());
                let score = -runs[k].score;
                if score > alpha && score < beta {
                    want.push((-beta, -alpha));
                    opened += 1;
                }
                let got: Vec<_> = runs.iter().map(|r| (r.alpha, r.beta)).collect();
                assert_eq!(got, want, "{}", what());
                assert!(-runs.last().unwrap().score <= alpha || runs.last().unwrap().depth == depth - 1, "{}", what());
            }
            alpha = alpha.max(-runs.last().unwrap().score);
        }
        assert!(n.score <= n.alpha || n.score >= alpha, "{}", t.at(id));
        true
    };
    every_node(&mut check);
    // A root search without earlier iterations finds its best move late.
    let unprepared = big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let mut trees = Vec::new();
        for (fen, _) in POSITIONS {
            rig.set(fen);
            let mut moves = rig.legal();
            let nodes = record(|| {
                rig.root(6, -INF, INF, &mut moves);
            });
            trees.push(Tree { name: fen.into(), nodes });
        }
        trees
    });
    every_node_of(&unprepared, &mut check);
    assert!(verified > 0 && opened > 0 && at_root > 0);
}

#[test]
#[ignore = "describes today's search rule"]
fn a_child_of_an_expected_cut_node_is_an_expected_all_node() {
    let _rule = Rule("Expected cut nodes and all nodes alternate.");
    every_node(|t, id, n| {
        let p = if n.kind == Kind::Main { t.parts(id) } else { return false };
        assert!(null_window(n) || !n.cut_node, "a cut node with an open window: {}", t.at(id));
        let flag = |c: usize| t.nodes[c].cut_node;
        for c in p.null.into_iter().chain(p.probcut.iter().filter_map(|c| c.1)) {
            assert_eq!(flag(c), !n.cut_node, "{}", t.at(id));
        }
        for (i, tried) in p.tried.iter().enumerate() {
            let child = &t.nodes[tried.searches[0]];
            if !null_window(child) {
                assert!(!child.cut_node, "{}", t.at(id));
            } else if n.cut_node && i == 0 {
                assert!(!child.cut_node, "{}", t.at(id));
            } else if !n.cut_node && null_window(n) {
                assert!(child.cut_node, "{}", t.at(id));
            }
        }
        !p.tried.is_empty()
    });
}

/// Reductions of the ordinary quiets of one node, all of which fail low by far
/// (so nothing but the rule decides): (move, gives check, plies), in order.
fn reductions(rig: &mut Rig, depth: i32, beta_above: i32, cut_node: bool) -> Vec<(Move, bool, i32)> {
    let alpha = 5000;
    let board = bare(&mut rig.board);
    let t = Tree {
        name: String::new(),
        nodes: record(|| {
            rig.negamax_as(depth, alpha, alpha + beta_above, 4, cut_node);
        }),
    };
    let p = t.parts(0);
    let depth = t.move_depth(0, &p);
    let info = CheckInfo::new(&board);
    let late = p.tried.iter().skip(rig.engine.search_params.lmr_min_move_index);
    late.filter(|m| !is_tactical_move(&board, m.mv))
        .map(|m| (m.mv, info.gives_check(&board, m.mv), depth - 1 - t.nodes[m.searches[0]].depth))
        .collect()
}

/// `more` and `less` prepare a node; over all positions the first must be
/// reduced more, and never less.
#[track_caller]
fn assert_reduced_more(depth: i32, window: i32, more: impl Fn(&mut Rig) -> bool + Sync, less: impl Fn(&mut Rig) -> bool + Sync) {
    let (m, l) = big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let mut sums = (0, 0);
        for (fen, _) in POSITIONS {
            let mut sum = |prepare: &dyn Fn(&mut Rig) -> bool| {
                rig.set(fen);
                if rig.board.is_in_check(rig.board.side_to_move) {
                    return 0;
                }
                let cut_node = prepare(&mut rig);
                reductions(&mut rig, depth, window, cut_node).iter().map(|r| r.2).sum()
            };
            let (m, l): (i32, i32) = (sum(&more), sum(&less));
            assert!(m >= l, "{m} plies against {l} in {fen}");
            sums = (sums.0 + m, sums.1 + l);
        }
        sums
    });
    assert!(m > l, "{m} plies against {l}");
}

const OPEN: i32 = 100;

#[test]
#[ignore = "describes today's search rule"]
fn moves_at_an_expected_cut_node_are_reduced_more() {
    let _rule = Rule("Moves at an expected cut node are reduced more.");
    // Whatever the terms are tuned to, here and below they are on.
    let node = |cut_node: bool| {
        move |rig: &mut Rig| {
            rig.engine.search_params.lmr_cut_node_1024 = 1024;
            cut_node
        }
    };
    assert_reduced_more(8, OPEN, node(true), node(false));
}

#[test]
#[ignore = "describes today's search rule"]
fn moves_are_reduced_more_when_the_eval_is_not_improving() {
    let _rule = Rule("Moves are reduced more when the eval is not improving.");
    let two_plies_ago = |eval: i32| {
        move |rig: &mut Rig| {
            rig.engine.search_params.lmr_not_improving = 1;
            // The opponent's eval, one ply ago, says the opposite.
            (rig.search.static_evals[2], rig.search.static_evals[3]) = (eval, -eval);
            false
        }
    };
    assert_reduced_more(8, OPEN, two_plies_ago(9000), two_plies_ago(-9000));
}

#[test]
#[ignore = "describes today's search rule"]
fn moves_with_a_bad_history_are_reduced_more() {
    let _rule = Rule("Moves with a bad history are reduced more.");
    if crate::tunables::lmr_hist_continuous() != 0 && crate::tunables::lmr_hist_mul_1024() <= 0 {
        return; // tuned away
    }
    let history = |value: i16| {
        move |rig: &mut Rig| {
            rig.engine.history.iter_mut().flatten().flatten().flatten().flatten().for_each(|h| *h = value);
            false
        }
    };
    assert_reduced_more(8, OPEN, history(-8000), history(8000));
}

#[test]
#[ignore = "describes today's search rule"]
fn moves_of_a_position_once_on_the_principal_variation_are_reduced_less() {
    let _rule = Rule("Moves of a position once on the principal variation are reduced less.");
    use crate::tunables::*;
    if tt_pv_lmr_1024() == 0 {
        return; // tuned away
    }
    // Deeper than any prune at a null window.
    let depth = futility_max_depth().max(see_quiet_max_depth()).max(RFP_MAX_DEPTH) + 1;
    let stored = |pv: bool| {
        move |rig: &mut Rig| {
            let first = rig.legal()[0];
            rig.store(0, 0, 4, Bound::Upper, Some(first), pv);
            false
        }
    };
    assert_reduced_more(depth, 1, stored(false), stored(true));
}

/// The eval margins move reductions between late quiets; over a search they must
/// not add any at a depth, at PV nodes least of all (centred on 100k-node searches
/// and all node types at once, PV nodes got 0.4 to 1 ply more).
#[test]
fn eval_margins_keep_the_mean_reduction_of_each_depth() {
    let _rule = Rule("Late reductions by eval margins keep their mean at each depth.");
    let sums = big_stack(|| {
        let mut rig = Rig::new(QUIET);
        rig.engine.set_hash(16);
        for fen in MIDDLEGAMES {
            rig.set(fen);
            for depth in 1..=LEVEL_DEPTH {
                rig.negamax(depth, -INF, INF, 0);
            }
        }
        margin_level::take()
    });
    for (pv, sums) in sums.iter().enumerate() {
        for depths in [3..=5usize, 6..=8, 9..=12] {
            let (sum, count) = sums[depths.clone()].iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
            assert!(count > 300, "only {count} late quiets at depth {depths:?}, PV {pv}");
            let mean = sum as f64 / count as f64;
            println!("PV {pv} depth {depths:?}: {mean:+.3} plies over {count}");
            assert!(mean.abs() < 0.25, "{mean:+.3} plies at depth {depths:?}, PV {pv}");
        }
    }
}

const LEVEL_DEPTH: i32 = 15;
const MIDDLEGAMES: [&str; 8] = [
    "r1bq1rk1/pppn1ppp/3bpn2/3p4/2PP4/2N1PN2/PPQ2PPP/R1B1KB1R w KQ - 2 8",
    "4rrk1/pp1n3p/3q2pQ/2p1pb2/2PP4/2P3N1/P2B2PP/4RRK1 b - - 7 19",
    "r3r1k1/2p2ppp/p1p1bn2/8/1q2P3/2NPQN2/PPP3PP/R4RK1 b - - 2 15",
    "r1bqkb1r/1p2pppp/p1np1n2/8/3NP3/2N1B3/PPP2PPP/R2QKB1R w KQkq - 0 7",
    "r2q1rk1/1b1nbppp/pp1ppn2/8/2PNP3/1PN1BP2/P2QB1PP/R4RK1 w - - 0 13",
    "r1b2rk1/pp2ppbp/2n3p1/q7/3PP3/2P1BN2/P2Q1PPP/2R1KB1R b K - 3 12",
    "2rq1rk1/pb2bppp/1p2pn2/3n4/3P4/P1NB1N2/1P2QPPP/R1BR2K1 w - - 2 14",
    "8/2p5/3p4/KP5r/1R3pk1/4P1p1/5P2/8 w - - 0 1",
];

#[test]
#[ignore = "describes today's search rule"]
fn a_later_move_is_reduced_at_least_as_much_and_a_check_less() {
    let _rule = Rule("Later moves are reduced more, checks less.");
    big_stack(|| {
        let table = build_lmr_table();
        // From the first depth and move index that are reduced; values may be negative.
        // The centring of the eval margins and of refuted moves may fall a little from
        // depth to depth, most at 3 to 4 (0.15 ply), where the cap on reductions ends.
        const DIP: i32 = 160;
        for (table, d) in table.iter().flat_map(|t| (4..LMR_MAX_DEPTH).map(move |d| (t, d))) {
            for m in 4..LMR_MAX_MOVES {
                assert!(table[d][m] + DIP >= table[d - 1][m] && table[d][m] >= table[d][m - 1], "depth {d} move {m}");
            }
        }
        let mut rig = Rig::new(QUIET);
        // In a search the history learns between two moves, so compare sums.
        let (mut early, mut late) = (0, 0);
        for (fen, _) in POSITIONS {
            rig.set(fen);
            if rig.board.is_in_check(rig.board.side_to_move) {
                continue;
            }
            let all = reductions(&mut rig, 8, OPEN, false);
            let plain: Vec<i32> = all.iter().filter(|r| !r.1).map(|r| r.2).collect();
            let half = plain.len() / 2;
            early += plain[..half].iter().sum::<i32>();
            late += plain[plain.len() - half..].iter().sum::<i32>();
        }
        assert!(late > early, "{early} plies, then {late}");
        // The same moves with the enemy king on every square: a check from one,
        // a plain move from another. (Plies, count) of both, by move.
        let mut moves = std::collections::BTreeMap::<u16, [(i32, i32); 2]>::new();
        for square in 0..64u8 {
            rig.set("7k/8/8/3N4/1Q6/8/PP6/1K5R w - - 0 1");
            let (king, home) = (rig.board.squares[63], rig.board.squares[square as usize]);
            if square != 63 && home.is_some() {
                continue;
            }
            (rig.board.squares[63], rig.board.black_king_sq) = (None, Some(square));
            rig.board.squares[square as usize] = king;
            rig.board.bb = rig.board.recompute_bb();
            rig.board.attach_nnue(rig.engine.active_net());
            rig.path = vec![board_hash(&rig.board, &rig.engine.zobrist)];
            if rig.board.is_in_check(Color::Black) {
                continue;
            }
            for (mv, check, plies) in reductions(&mut rig, 8, OPEN, false) {
                let sum = &mut moves.entry(mv.raw()).or_default()[check as usize];
                *sum = (sum.0 + plies, sum.1 + 1);
            }
        }
        let both = moves.values().filter(|[plain, check]| plain.1 > 0 && check.1 > 0);
        let less: f64 = both.map(|[plain, check]| plain.0 as f64 / plain.1 as f64 - check.0 as f64 / check.1 as f64).sum();
        assert!(less > 0.0, "checks are reduced {less} plies less");
    });
}

// ---- Extensions ------------------------------------------------------------

#[test]
#[ignore = "describes today's search rule"]
fn a_node_in_check_is_searched_a_ply_deeper_once() {
    let _rule = Rule("A node in check is searched one ply deeper, once.");
    // The depth at which a node tests its table move for being singular
    // depends on its own depth alone, so an extension there counts once.
    let mut tested = std::collections::HashMap::new();
    every_node(|t, id, n| {
        let p = if n.kind == Kind::Main { t.parts(id) } else { return false };
        if let Some(v) = p.verification.map(|v| &t.nodes[v]) {
            let own = n.depth + n.in_check as i32;
            let its = v.depth + v.in_check as i32;
            assert_eq!(*tested.entry(own).or_insert(its), its, "{}", t.at(id));
        }
        // Without a table move the ply may go again.
        let known = n.entry.and_then(|e| e.best).is_some() && n.excluded.is_none();
        if !n.in_check || !known || p.tried.is_empty() {
            return false;
        }
        for tried in p.tried.iter().skip(1) {
            assert_eq!(t.nodes[tried.searches[0]].depth, n.depth, "{}", t.at(id));
        }
        p.tried.len() > 1
    });
    // Depth 0 in check is no quiescence node.
    big_stack(|| {
        let mut rig = Rig::new("4k3/8/8/8/4q3/8/PP6/R3K2R w - - 0 1");
        let nodes = record(|| {
            rig.negamax(0, -INF, INF, 2);
        });
        assert!(nodes.iter().all(|n| !(n.handoff && n.ply == 2)));
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn the_table_move_is_extended_only_when_every_other_move_fails_below_it() {
    let _rule = Rule("The table move is extended only when a singular test has shown every other move to fail below it.");
    let (mut singular, mut not) = (0, 0);
    every_node(|t, id, n| {
        let p = if n.kind == Kind::Main { t.parts(id) } else { return false };
        let normal = n.depth + n.in_check as i32 - 1;
        let known = n.entry.and_then(|e| e.best);
        let first = p.tried.first().filter(|m| Some(m.mv) == known).map(|m| t.nodes[m.searches[0]].depth);
        let Some(v) = p.verification.map(|v| &t.nodes[v]) else {
            assert!(first.is_none_or(|d| d == normal), "extended untested: {}", t.at(id));
            return false;
        };
        let e = n.entry.unwrap();
        assert!(v.excluded.is_some() && v.excluded == known && n.excluded.is_none(), "{}", t.at(id));
        assert!(e.bound != Bound::Upper, "nothing says the move is good: {}", t.at(id));
        assert!(null_window(v) && v.beta <= score_from_tt(e.score, n.ply), "{}", t.at(id));
        assert!(v.depth < n.depth && !v.allow_null, "{}", t.at(id));
        let Some(first) = first else {
            // Multi-cut: another move beats beta as well.
            assert!(null_window(n) && v.score >= n.beta && n.score >= n.beta, "{}", t.at(id));
            return true;
        };
        if v.score < v.beta {
            assert!(first > normal, "singular, not extended: {}", t.at(id));
            singular += 1;
        } else {
            assert!(first <= normal, "not singular, extended: {}", t.at(id));
            not += 1;
        }
        true
    });
    assert!(singular > 0 && not > 0);
}

#[test]
#[ignore = "describes today's search rule"]
fn a_singular_test_looks_at_the_alternatives() {
    let _rule = Rule("A singular test searches the other moves: no static prune, null move, ProbCut or quiescence instead.");
    every_node(|t, id, n| {
        let Some(left_out) = n.excluded else { return false };
        let p = t.parts(id);
        assert!(p.handoff.is_none() && p.null.is_none() && p.probcut.is_empty() && p.verification.is_none(), "{}", t.at(id));
        let alone = n.position.legal() == [left_out];
        assert!(!p.tried.is_empty() || alone || n.score == 0, "{}", t.at(id));
        true
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn singular_extensions_on_a_path_stay_within_their_budget() {
    let _rule = Rule("Singular extensions on a path stay within their budget.");
    let mut most = 0;
    every_node(|t, id, n| {
        if n.kind == Kind::Root {
            return false;
        }
        // Count them on the way up, and compare with the search's own count.
        let (mut taken, mut i) = (0, id);
        while let Some(parent) = t.nodes[i].parent {
            let (up, child) = (&t.nodes[parent], &t.nodes[i]);
            let extended = child.kind == Kind::Main
                && up.kind == Kind::Main
                && child.ply > up.ply
                && child.depth > up.depth + up.in_check as i32 - 1;
            taken += extended as i32;
            i = parent;
        }
        if n.ply < MAX_PLY && n.kind == Kind::Main {
            assert_eq!(n.singular_on_path, taken, "{}", t.at(id));
        }
        // One is granted while the path is still within budget.
        assert!((taken - 1) * crate::tunables::se_path_plies_x4() < 4 * n.ply as i32, "{taken}: {}", t.at(id));
        most = most.max(taken);
        taken > 0
    });
    assert!(most > 1);
}

// ---- Quiescence ------------------------------------------------------------

#[test]
#[ignore = "describes today's search rule"]
fn quiescence_out_of_check_tries_exactly_the_captures_that_lose_nothing() {
    let _rule = Rule("Quiescence out of check tries exactly the captures and queen promotions that lose nothing.");
    every_node(|t, id, n| {
        let p = if n.kind == Kind::Quiescence && !n.in_check { t.parts(id) } else { return false };
        if p.tried.is_empty() {
            return false;
        }
        let board = n.position.board();
        let sound = |mv: Move| is_tactical_move(&board, mv) && see(&board, mv) >= 0;
        for m in &p.tried {
            assert!(sound(m.mv), "{} at {}", move_to_uci(m.mv), t.at(id));
        }
        if n.score < n.beta {
            for mv in skipped(n, &p) {
                assert!(!sound(mv), "{} skipped at {}", move_to_uci(mv), t.at(id));
            }
        }
        true
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn quiescence_in_check_tries_every_move_and_may_not_stand_pat() {
    let _rule = Rule("Quiescence in check tries every move.");
    every_node(|t, id, n| {
        if n.kind != Kind::Quiescence || !n.in_check || n.score >= n.beta || n.handoff {
            return false;
        }
        let p = t.parts(id);
        if p.tried.is_empty() {
            return false;
        }
        assert!(skipped(n, &p).is_empty(), "{}", t.at(id));
        let best = p.tried.iter().map(|m| -t.nodes[m.searches[0]].score).max().unwrap();
        assert!(n.score == best || n.score == 0, "{}", t.at(id));
        true
    });
    big_stack(|| {
        // A queen up, but every move loses it or the king.
        let mut rig = Rig::new("6k1/8/8/8/8/8/r7/1r4K1 w - - 0 1");
        assert_eq!(rig.quiescence(-INF, INF, 2), mated(2));
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn quiescence_out_of_check_may_decline_every_capture() {
    let _rule = Rule("Quiescence out of check starts from the static eval.");
    every_node(|t, id, n| {
        if n.kind != Kind::Quiescence || n.in_check || n.children.is_empty() {
            return false;
        }
        assert!(n.score >= n.static_eval, "{}", t.at(id));
        // The captures need only beat it.
        let first = &t.nodes[n.children[0]];
        assert_eq!(first.beta, -n.alpha.max(n.static_eval).max(if first.beta == 0 { 0 } else { -INF }), "{}", t.at(id));
        true
    });
}

// ---- Move order and what the search learns ---------------------------------

#[test]
#[ignore = "describes today's search rule"]
fn the_table_move_is_tried_first() {
    let _rule = Rule("The table move is tried first.");
    every_node(|t, id, n| {
        let p = t.parts(id);
        let (Some(first), Some(best)) = (p.tried.first(), n.entry.and_then(|e| e.best)) else { return false };
        if n.kind != Kind::Main || n.excluded.is_some() {
            return false;
        }
        assert_eq!(move_to_uci(first.mv), move_to_uci(best), "{}", t.at(id));
        true
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_cutoff_credits_its_move_and_blames_only_the_moves_tried_before() {
    let _rule = Rule("A cutoff credits its move and blames only the moves tried before it.");
    let (mut quiet_cuts, mut capture_cuts) = (0, 0);
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        for (fen, _) in POSITIONS {
            rig.set(fen);
            for first in rig.legal() {
                // A one-ply search: its children are all quiescence.
                let start = |rig: &mut Rig| {
                    rig.set(fen);
                    rig.make(first);
                    let board = &rig.board;
                    !board.is_in_check(board.side_to_move)
                };
                if !start(&mut rig) {
                    continue;
                }
                let best = rig.negamax(1, -INF, INF, 3);
                start(&mut rig);
                let t = Tree {
                    name: fen.into(),
                    nodes: record(|| {
                        rig.negamax(1, best - 200, best, 3);
                    }),
                };
                let mut p = t.parts(0);
                if t.nodes[0].score < best || p.tried.is_empty() {
                    continue;
                }
                let cutter = p.tried.pop().unwrap().mv;
                let tried: Vec<Move> = p.tried.iter().map(|m| m.mv).collect();
                let (board, engine) = (&rig.board, &rig.engine);
                let side = board.side_to_move;
                let maps = node_threat_maps(board, &engine.search_params);
                let threats = history_threats(&maps, &engine.search_params);
                let quiet_cut = !is_tactical_move(board, cutter);
                // Two pieces of a kind that go to the same square share a slot.
                let slot = |mv: Move| (mover_kind(board, mv), mv.to());
                let shared = |mv: Move| tried.iter().chain([&cutter]).any(|&o| o != mv && slot(o) == slot(mv));
                for mv in t.nodes[0].position.legal().into_iter().filter(|&mv| !shared(mv)) {
                    let what = format!("{} after the cutoff by {} in {fen}", move_to_uci(mv), move_to_uci(cutter));
                    let (before, cut) = (tried.contains(&mv), mv == cutter);
                    if is_tactical_move(board, mv) {
                        // Promotions without a capture have no capture history.
                        if is_capture_move(board, mv) && (cut || before) {
                            assert_eq!(capture_history_score(engine, side, board, mv).signum(), cut as i32 - before as i32, "{what}");
                            capture_cuts += cut as usize;
                        }
                        continue;
                    }
                    let sign = if quiet_cut { cut as i32 - before as i32 } else { 0 };
                    assert_eq!(history_score(&engine.history, side, threats, mv).signum(), sign, "{what}");
                    assert_eq!(continuation_history_score(engine, board, Some(first), mv).signum(), sign, "{what}");
                }
                let remembered = quiet_cut.then_some(cutter);
                assert_eq!(counter_move_for(engine, side, Some(first)), remembered);
                assert_eq!(rig.search.killers[3], [remembered, None]);
                quiet_cuts += (quiet_cut && !tried.is_empty()) as usize;
            }
        }
    });
    assert!(quiet_cuts > 0 && capture_cuts > 0);
}

#[test]
#[ignore = "describes today's search rule"]
fn the_last_two_different_quiet_cutoffs_are_the_killers() {
    let _rule = Rule("The last two different quiet cutoffs are the killers.");
    every_node(|t, id, n| {
        let p = if n.kind == Kind::Main { t.parts(id) } else { return false };
        let Some(last) = p.tried.last().filter(|_| n.score >= n.beta && p.verification.is_none() && n.score != 0) else { return false };
        if is_tactical_move(&n.position.board(), last.mv) || -t.nodes[*last.searches.last().unwrap()].score < n.beta {
            return false;
        }
        let older = if n.killers[0] == Some(last.mv) { n.killers[1] } else { n.killers[0] };
        assert_eq!(n.killers_after, [Some(last.mv), older], "{}", t.at(id));
        true
    });
}

#[test]
#[ignore = "describes today's search rule"]
fn a_search_result_moves_the_eval_of_like_positions_towards_it() {
    let _rule = Rule("The correction learns from quiet results whose bound contradicts the eval, by side to move.");
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        let idx = CorrIdx::new(&rig.board, None);
        rig.board.side_to_move = rig.board.side_to_move.opposite();
        let other_side = CorrIdx::new(&rig.board, None);
        rig.board.side_to_move = rig.board.side_to_move.opposite();
        let quiet = parse_uci_move(&mut rig.board, "a2a3");
        // (result, bound, effect on an eval of 0): a bound only counts if it
        // contradicts the eval.
        for (result, bound, effect) in [
            (200, Bound::Exact, 1),
            (-200, Bound::Exact, -1),
            (200, Bound::Lower, 1),
            (-200, Bound::Lower, 0),
            (-200, Bound::Upper, -1),
            (200, Bound::Upper, 0),
            (-mated(9), Bound::Exact, 0),
            (mated(9), Bound::Exact, 0),
        ] {
            let Rig { board, engine, .. } = &mut rig;
            engine.corr.clear();
            for _ in 0..500 {
                update_correction(engine, board, &idx, 8, result, quiet, 0, bound);
            }
            let learnt = engine.corr.apply(&idx, 0);
            assert_eq!(learnt.signum(), effect, "result {result}");
            assert!(learnt.abs() < 1000, "unbounded: {learnt}");
            assert_eq!(engine.corr.apply(&other_side, 0), 0, "the other side to move has its own");
        }
        // A capture's gain is not an error of the static eval.
        rig.set("4k3/8/8/3q4/4P3/8/8/4K3 w - - 0 1");
        let takes = parse_uci_move(&mut rig.board, "e4d5");
        let idx = CorrIdx::new(&rig.board, None);
        update_correction(&mut rig.engine, &rig.board, &idx, 8, 900, takes, 0, Bound::Lower);
        assert_eq!(rig.engine.corr.apply(&idx, 0), 0);
    });
}

// ---- Root and iterations ---------------------------------------------------

#[test]
#[ignore = "describes today's search rule"]
fn the_move_played_comes_from_a_finished_iteration() {
    let _rule = Rule("The move and score come from the last finished iteration.");
    big_stack(|| {
        let mut rig = Rig::new(QUIET);
        for (fen, _) in &POSITIONS[..4] {
            for limit in [1, 50, 700, 3000, 11_000] {
                rig.set(fen);
                let played = handle_go(&format!("go nodes {limit}"), &mut rig.board, &mut rig.engine).unwrap();
                assert!(parse_uci_move(&mut rig.board, &played).is_some(), "{played} in {fen}");
                let (depth, score) = (LAST_SEARCH_DEPTH.get(), LAST_SEARCH_SCORE.get());
                if depth > 0 {
                    rig.set(fen);
                    let full = handle_go(&format!("go depth {depth}"), &mut rig.board, &mut rig.engine).unwrap();
                    assert_eq!((played, score), (full, LAST_SEARCH_SCORE.get()), "{limit} nodes in {fen}");
                }
            }
        }
    });
}
