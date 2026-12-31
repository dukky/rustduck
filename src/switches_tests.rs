//! The package of small rules (`switches.rs`): each acts where it should and
//! nowhere else. Settings are per thread in test builds, so every test turns
//! its own rule on, inside `big_stack`.
//!
//! The invariants of `search_rules.rs` hold with any rule on too:
//! `OnLmpDeep=1000 cargo test --release search::rules`.

use super::*;
use crate::tunables as t;
use switches::*;

fn set(name: &str, value: i32) {
    assert!(t::set(&name.to_ascii_lowercase(), value), "{name}");
}

fn hits(rule: Rule) -> i64 {
    REACH.with_borrow_mut(|r| std::mem::take(&mut r[rule as usize]))
}

const ALL_OFF: [&str; 17] = [
    "OnLmpDeep", "OnLmrEvasion", "OnFollowup", "OnEvalHist", "OnNmpGap", "OnLmrTtCapture", "OnLmpImproving",
    "OnLmrSlowRefute", "OnTtCutCredit", "OnCorrPair", "OnRfpHist", "OnLmrChildCorr", "OnQuietSum", "OnRfpOppWorse",
    "OnLowPly", "OnNothing", "OnHalfSpeed",
];

/// Runs the test with every rule off, whatever the environment asks for.
fn alone<T: Send>(run: impl FnOnce() -> T + Send) -> T {
    big_stack(|| {
        ALL_OFF.iter().for_each(|n| set(n, 0));
        run()
    })
}

/// A quiet middlegame node with many quiet moves, searched at ply 2 with its
/// window `above` its static eval. The table move keeps the depth as given.
const MANY_QUIETS: &str = "r1bq1rk1/pp2bppp/2n1pn2/2pp4/3P1B2/2PBPN2/PP1N1PPP/R2QK2R w KQ - 0 9";

fn searched(rig: &mut Rig, fen: &str, depth: i32, above: i32, table_move: Option<&str>) -> Tree {
    rig.set(fen);
    let eval = rig.static_eval();
    if let Some(uci) = table_move {
        let mv = parse_uci_move(&mut rig.board, uci).unwrap();
        rig.store(0, eval, 2, Bound::Upper, Some(mv), false);
    }
    let nodes = record(|| {
        rig.negamax(depth, eval + above, eval + above + 1, 2);
    });
    Tree { name: fen.into(), nodes }
}

/// Moves tried at the first node, with the depth of their first search.
fn first_depths(tree: &Tree) -> Vec<(Move, i32)> {
    tree.parts(0).tried.iter().map(|m| (m.mv, tree.nodes[m.searches[0]].depth)).collect()
}

#[test]
fn off_no_rule_acts_and_nothing_is_allocated() {
    alone(|| {
        let mut rig = Rig::new(POSITIONS[0].0);
        for (fen, depth) in POSITIONS {
            rig.set(fen);
            rig.deepen(depth);
        }
        let today = [Rule::LmrPvNode, Rule::CaptureWin];
        for &rule in RULES.iter().filter(|r| (**r as usize) < Rule::RfpAsked as usize && !today.contains(r)) {
            assert_eq!(hits(rule), 0, "{rule:?}");
        }
        assert!(today.map(hits).iter().all(|&n| n > 0));
        assert!(rig.engine.rule_tables.is_none() && !need_tables() && !need_arrivals());
        let p = SearchParams::default();
        for improving in [false, true] {
            assert_eq!([1, 2, 3].map(|d| lmp_limit(&p, d, improving)), [p.lmp_limit_d1, p.lmp_limit_d2, p.lmp_limit_d3]);
            assert!((4..20).all(|d| lmp_limit(&p, d, improving) == usize::MAX));
        }
        assert_eq!((evasion_reduction(20, 30, &p), null_gap_plies(5000), tt_capture_term(true), tt_capture_term(false)), (0, 0, 0, 0));
        assert_eq!(rfp_margin(&p, 2, false, 0, true, Some(9000)), rfp_margin(&p, 2, false, 0, false, None));
        // The tuner's ends: a little drift does not turn a rule over.
        for (value, is_on) in [(0, false), (60, false), (499, false), (500, true), (940, true), (1000, true)] {
            set("OnLmpDeep", value);
            assert_eq!(on::lmp_deep(), is_on, "{value}");
        }
    });
}

#[test]
fn moves_are_counted_out_at_depths_4_to_8_too() {
    alone(|| {
        let p = SearchParams::default();
        let mut rig = Rig::new(QUIET);
        let mut stopped = |on| {
            set("OnLmpDeep", on);
            (2..=10).filter(|&d| { searched(&mut rig, MANY_QUIETS, d, 40, Some("e1g1")); hits(Rule::LmpDeep) > 0 }).collect::<Vec<_>>()
        };
        assert_eq!(stopped(0), []);
        // At 9 and 10 only nodes below can be counted out; at 2 and 3 none is that deep.
        assert_eq!(stopped(1000), [4, 5, 6, 7, 8, 9, 10]);
        set("OnLmpDeep", 1000);
        assert_eq!([3, 4, 8].map(|d| lmp_limit(&p, d, false)), [p.lmp_limit_d3, p.lmp_limit_d3 + 5, p.lmp_limit_d3 + 25]);
        assert_eq!(lmp_limit(&p, 9, false), usize::MAX);
        // The node itself: no more quiets than the limit, apart from the
        // refutations; captures still come after them.
        let tree = searched(&mut rig, MANY_QUIETS, 5, 60, Some("e1g1"));
        let tried = first_depths(&tree);
        assert!(tried.len() >= lmp_limit(&p, 5, false) && tried.len() <= lmp_limit(&p, 5, false) + 8, "{}", tried.len());
        // OnLmpImproving narrows and widens every limit, the deep ones too.
        set("OnLmpImproving", 1000);
        assert_eq!([1, 3, 4].map(|d| lmp_limit(&p, d, false)), [5, 10, 15]);
        assert_eq!([1, 3, 4].map(|d| lmp_limit(&p, d, true)), [7, 17, 23]);
        assert_eq!(lmp_limit(&p, 9, true), usize::MAX);
    });
}

#[test]
fn move_counts_follow_improving() {
    alone(|| {
        let mut rig = Rig::new(QUIET);
        let mut tried = |two_plies_ago: i32, on: i32| {
            set("OnLmpImproving", on);
            rig.set(MANY_QUIETS);
            let eval = rig.static_eval();
            rig.search.static_evals[0] = eval + two_plies_ago;
            let nodes = record(|| { rig.negamax(2, eval + 40, eval + 41, 2); });
            Tree { name: "improving".into(), nodes }.parts(0).tried.len()
        };
        assert!(tried(-300, 1000) > tried(-300, 0), "improving: more are searched");
        assert!(tried(300, 1000) < tried(300, 0), "not improving: fewer are");
    });
}

#[test]
fn only_late_deep_quiet_evasions_are_reduced() {
    alone(|| {
        let p = SearchParams::default();
        set("OnLmrEvasion", 1000);
        let (d, i) = (p.lmr_min_depth, p.lmr_min_move_index);
        assert_eq!([(d, i), (20, 30), (d - 1, 30), (20, i - 1)].map(|(d, i)| evasion_reduction(d, i, &p)), [1, 1, 0, 0]);
        assert!((1..30).all(|d| evasion_reduction(d, 30, &p) <= (d - 2).max(0)));
        // A pawn check and six quiet king moves: every reply fails low.
        let mut rig = Rig::new(QUIET);
        let mut depths = |on| {
            set("OnLmrEvasion", on);
            let tree = searched(&mut rig, "8/8/8/4k3/3P4/4P3/8/K7 b - - 0 1", 10, 5000, None);
            first_depths(&tree).iter().map(|m| m.1).collect::<Vec<_>>()
        };
        let (off, on) = (depths(0), depths(1000));
        assert_eq!(off.len(), 6);
        assert_eq!((&on[..3], on[3..].to_vec()), (&off[..3], off[3..].iter().map(|d| d - 1).collect()));
        // Out of check the rule is silent.
        hits(Rule::LmrEvasion);
        rig.set(MANY_QUIETS);
        let eval = rig.static_eval();
        let nodes = record(|| { rig.negamax(3, eval + 40, eval + 41, 2); });
        let checks = nodes.iter().any(|n| n.in_check && n.kind == Kind::Main && n.children.len() > i);
        assert!(checks || hits(Rule::LmrEvasion) == 0);
    });
}

/// The picker's two quiet lists at a node with random histories.
fn quiet_lists(rig: &mut Rig, own: Option<usize>, ply: usize, kernel: Kernel) -> [Vec<(u16, i32)>; 2] {
    let mut moves = rig.legal();
    let maps = node_threat_maps(&rig.board, &rig.engine.search_params);
    let mut p = MovePicker::new(&rig.board, &rig.engine, None, None, rig.prev, &[None, None], None, Some(maps), &mut moves);
    (p.own_row, p.ply) = (own, ply);
    p.score_quiets_with(&rig.board, &rig.engine, kernel);
    [&p.bufs.priority_quiets, &p.bufs.quiets].map(|l| (0..l.len()).map(|i| (l.mv(i).raw(), l.score(i))).collect())
}

/// Random numbers in main, continuation, follow-up and low-ply history.
fn fill_histories(rig: &mut Rig, seed: u64) {
    let mut seed = seed;
    let mut value = || [0, 1, -1][(crate::tt::splitmix64(&mut seed) % 3) as usize] * (crate::tt::splitmix64(&mut seed) % 16_385) as i16;
    let engine = &mut *rig.engine;
    engine.history.as_flattened_mut().as_flattened_mut().as_flattened_mut().as_flattened_mut().iter_mut().for_each(|h| *h = value());
    engine.continuation_history.as_flattened_mut().as_flattened_mut().iter_mut().for_each(|h| *h = value());
    let tables = engine.rule_tables.get_or_insert_with(RuleTables::new_boxed);
    tables.followup.as_flattened_mut().as_flattened_mut().iter_mut().for_each(|h| *h = value());
    tables.low_ply.as_flattened_mut().as_flattened_mut().iter_mut().for_each(|h| *h = value());
}

#[test]
fn rules_that_rank_quiets_add_their_term_and_leave_the_lists() {
    alone(|| {
        let mut rig = Rig::new(QUIET);
        let mut seen = [0; 3];
        for (n, (fen, _)) in POSITIONS.iter().enumerate() {
            rig.set(fen);
            for first in rig.legal() {
                rig.set(fen);
                rig.make(first);
                fill_histories(&mut rig, n as u64 * 1000 + first.raw() as u64);
                ["OnFollowup", "OnLowPly", "OnQuietSum"].iter().for_each(|n| set(n, 0));
                let own = Some(first.raw() as usize % 767 + 1);
                let plain = quiet_lists(&mut rig, own, 3, Kernel::Scalar);
                for (which, name) in ["OnFollowup", "OnLowPly", "OnQuietSum"].into_iter().enumerate() {
                    ["OnFollowup", "OnLowPly", "OnQuietSum"].iter().for_each(|n| set(n, 0));
                    set(name, 1000);
                    let lists = quiet_lists(&mut rig, own, 3, Kernel::Scalar);
                    let board = &rig.board;
                    let threats = history_threats(&node_threat_maps(board, &rig.engine.search_params), &rig.engine.search_params);
                    for (list, (now, was)) in lists.iter().zip(&plain).enumerate() {
                        assert_eq!(now.len(), was.len(), "{name} moved a quiet between the lists");
                        for (&(raw, score), &(raw0, score0)) in now.iter().zip(was) {
                            assert_eq!(raw, raw0);
                            let mv = Move::from_raw(raw);
                            let (kind, from, to) = (mover_kind(board, mv), mv.from() as usize, mv.to() as usize);
                            let tables = rig.engine.rule_tables.as_ref().unwrap();
                            let main = history_score(&rig.engine.history, board.side_to_move, threats, mv);
                            let term = match which {
                                0 => tables.followup[own.unwrap()][kind][to] as i32,
                                1 => tables.low_ply[2][from][to] as i32,
                                _ => 0,
                            };
                            if list == 0 {
                                assert_eq!(score, score0 + term, "{name}");
                            } else if mv.raw() & 0x7000 == 0 {
                                let sum = main + continuation_history_score(&rig.engine, board, rig.prev, mv) - piece_value(PieceType::Pawn);
                                let ranked = |sum: i32| if which == 2 { sum } else { sum.max(main) };
                                let escape = score0 - sum.max(main);
                                assert_eq!(score, ranked(sum + term) + escape, "{name}");
                            }
                            seen[which] += (score != score0) as usize;
                        }
                    }
                }
                // All three together, by every kernel; without a row and past
                // the first plies nothing is added.
                ["OnFollowup", "OnLowPly", "OnQuietSum"].iter().for_each(|n| set(n, 1000));
                for kernel in Kernel::all() {
                    assert_eq!(quiet_lists(&mut rig, own, 3, kernel), quiet_lists(&mut rig, own, 3, Kernel::Scalar), "{kernel:?}");
                }
                set("OnQuietSum", 0);
                for ply in [0, LOW_PLIES + 1] {
                    assert_eq!(quiet_lists(&mut rig, None, ply, Kernel::Scalar), plain);
                }
            }
        }
        assert!(seen.iter().all(|&n| n > 200), "{seen:?}");
    });
}

#[test]
fn followup_and_low_ply_history_learn_from_cutoffs() {
    alone(|| {
        set("OnFollowup", 1000);
        set("OnLowPly", 1000);
        let mut rig = Rig::new("r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3");
        let (cut, failed) = (parse_uci_move(&mut rig.board, "f1b5").unwrap(), parse_uci_move(&mut rig.board, "h2h3").unwrap());
        let tables = rig.engine.rule_tables.as_mut().unwrap();
        tables.clear();
        let own = Some(700);
        tables.learn(&rig.board, own, 4, cut, 400, 300);
        tables.learn(&rig.board, own, 5, failed, -400, -300);
        tables.learn(&rig.board, None, 1, failed, -400, -300);
        let (b, h) = (cut.to() as usize, failed.to() as usize);
        assert_eq!((tables.followup[700][2][b], tables.followup[700][0][h]), (300, -300));
        assert_eq!((tables.low_ply[3][cut.from() as usize][b], tables.low_ply[0][failed.from() as usize][h]), (400, -400));
        assert_eq!(tables.followup.as_flattened().as_flattened().iter().filter(|&&x| x != 0).count(), 2);
        assert_eq!(tables.low_ply.as_flattened().as_flattened().iter().filter(|&&x| x != 0).count(), 2);
        tables.decay();
        assert_eq!(tables.followup[700][2][b], 150);
        // Every `go` forgets the first plies, a new game everything.
        rig.engine.tick_history_decay();
        let tables = rig.engine.rule_tables.as_ref().unwrap();
        assert!(tables.low_ply.as_flattened().as_flattened().iter().all(|&x| x == 0) && tables.followup[700][2][b] != 0);
        rig.engine.clear_for_new_game();
        assert_eq!(rig.engine.rule_tables.as_ref().unwrap().followup[700][2][b], 0);
        for (fen, depth) in POSITIONS {
            rig.set(fen);
            rig.deepen(depth);
        }
        assert!(hits(Rule::Followup) > 0 && hits(Rule::LowPly) > 0);
        rig.set(QUIET);
        let mut allowed = std::collections::HashSet::new();
        for own in rig.legal() {
            rig.set(QUIET);
            rig.make(own);
            allowed.insert(cont_row(&rig.board, Some(own)).unwrap());
        }
        rig.set(QUIET);
        let mut moves = rig.legal();
        rig.root(4, -INF, INF, &mut moves);
        // The row is that of the side's own move two plies before: four plies
        // deep the root side (white, the first six pieces) has only root moves.
        let rows = rig.engine.rule_tables.as_ref().unwrap().followup.iter().enumerate()
            .filter(|(i, r)| *i < 6 * 64 && r.as_flattened().iter().any(|&x| x != 0)).map(|(i, _)| i).collect::<Vec<_>>();
        assert!(!rows.is_empty() && rows.iter().all(|r| allowed.contains(r)), "{rows:?}");
    });
}

#[test]
fn a_quiet_move_is_credited_with_its_change_of_the_eval() {
    alone(|| {
        assert_eq!(eval_change_update(0), t::eval_hist_offset());
        assert_eq!([100, 5000, -5000].map(eval_change_update), [200 + t::eval_hist_offset(), 768, -768]);
        let mut rig = Rig::new(QUIET);
        let fresh = EngineState::new();
        let mut credited = 0;
        for (fen, _) in POSITIONS {
            rig.set(fen);
            for mv in rig.legal() {
                for (known, excluded) in [(true, false), (false, false), (true, true)] {
                    set("OnEvalHist", 1000);
                    rig.set(fen);
                    let mover = rig.board.side_to_move;
                    let threats = history_threats(&node_threat_maps(&rig.board, &rig.engine.search_params), &rig.engine.search_params);
                    let quiet = !is_tactical_move(&rig.board, mv);
                    rig.make(mv);
                    if rig.board.is_in_check(rig.board.side_to_move) || rig.legal().is_empty() {
                        continue;
                    }
                    let eval = rig.static_eval();
                    rig.search.corr_evals[2] = 30;
                    rig.search.arrivals[3] = if known { Arrival { quiet, threats, own: None, history: None } } else { Arrival::UNKNOWN };
                    if excluded {
                        rig.search.excluded[3] = Some(rig.legal()[0]);
                    }
                    // The table answers after the eval is known: a null window far below it.
                    rig.negamax(1, eval - 3001, eval - 3000, 3);
                    let expected = known && quiet && !excluded && !mv.is_castle();
                    let mut h = 0;
                    apply_gravity(&mut h, eval_change_update(-eval - 30));
                    let got = history_score(&rig.engine.history, mover, threats, mv);
                    let learnt = history_changes(&fresh, &rig.engine, mover);
                    let others = learnt.iter().filter(|c| (c.0.from(), c.0.to()) != (mv.from(), mv.to())).count();
                    if expected {
                        assert_eq!((got, others), (h as i32, 0), "{} in {fen}", move_to_uci(mv));
                        credited += 1;
                    } else if !excluded {
                        assert!(learnt.is_empty(), "{} in {fen}", move_to_uci(mv));
                    }
                }
            }
        }
        assert!(credited > 100, "{credited}");
    });
}

#[test]
fn a_null_move_far_over_beta_is_searched_shallower() {
    alone(|| {
        let mut rig = Rig::new(QUIET);
        let mut depth_below = |lead: i32, on: i32| {
            set("OnNmpGap", on);
            // Deep enough that reverse futility does not answer first.
            let tree = searched(&mut rig, MANY_QUIETS, 12, -lead - 1, Some("e1g1"));
            tree.nodes[tree.parts(0).null.expect("a null move")].depth
        };
        for (lead, plies) in [(50, 0), (199, 0), (200, 1), (450, 2), (600, 3), (1500, 3)] {
            assert_eq!(depth_below(lead, 0) - depth_below(lead, 1000), plies, "{lead}");
        }
        set("OnNmpGap", 1000);
        assert_eq!([-900, 0, 199, 200, 5000].map(null_gap_plies), [0, 0, 0, 1, 3]);
    });
}

#[test]
fn a_capturing_table_move_reduces_the_quiets_more() {
    alone(|| {
        let mut rig = Rig::new(QUIET);
        let mut change = |table_move: &str, size: i32| {
            set("LmrTtCapture1024", 1536);
            set("OnLmrTtCapture", 0);
            let off = first_depths(&searched(&mut rig, MANY_QUIETS, 9, 60, Some(table_move)));
            set("OnLmrTtCapture", 1000);
            set("LmrTtCapture1024", size);
            let on = first_depths(&searched(&mut rig, MANY_QUIETS, 9, 60, Some(table_move)));
            let late = SearchParams::default().lmr_min_move_index;
            assert!(off.iter().zip(&on).take(late).all(|(a, b)| a == b), "early moves keep their depth");
            off.iter().zip(&on).skip(late).filter(|(a, b)| a.0 == b.0).map(|(a, b)| b.1 - a.1).collect::<Vec<_>>()
        };
        let capture = change("d4c5", 1536);
        assert!(capture.iter().all(|&d| d <= 0) && capture.iter().any(|&d| d < 0), "{capture:?}");
        let quiet = change("e1g1", 1536);
        assert!(quiet.iter().all(|&d| d >= 0), "{quiet:?}");
        set("LmrTtCapture1024", 1024);
        assert_eq!(tt_capture_term(true) - tt_capture_term(false), 1024);
        assert!(tt_capture_term(false) < 0);
    });
}

/// The slots of the quiet history in which two engines differ, for one side.
fn history_changes(a: &EngineState, b: &EngineState, side: Color) -> Vec<(Move, i16, i16)> {
    let mut changes = Vec::new();
    let (a, b) = (&a.history[color_index(side)], &b.history[color_index(side)]);
    for (x, y) in a.iter().flatten().zip(b.iter().flatten()) {
        for from in 0..64u8 {
            for to in 0..64u8 {
                let (x, y) = (x[from as usize][to as usize], y[from as usize][to as usize]);
                if x != y {
                    changes.push((Move::new(from, to, None, false, false), x, y));
                }
            }
        }
    }
    changes
}

/// A table cutoff by a quiet move credits that move, for the side to move and
/// after the move before it; no other table result credits anything.
#[test]
fn a_table_cutoff_credits_its_quiet_move() {
    alone(|| {
        set("OnTtCutCredit", 1000);
        let mut rig = Rig::new(QUIET);
        let mut quiets = 0;
        let fresh = EngineState::new();
        for (fen, _) in POSITIONS {
            rig.set(fen);
            for first in rig.legal() {
                rig.set(fen);
                rig.make(first);
                let side = rig.board.side_to_move;
                let check = rig.board.is_in_check(side) as i32;
                let Some(&mv) = rig.legal().first() else { continue };
                // The opponent's piece going back: only a key collision brings it here.
                let foreign = Move::new(first.to(), first.from(), None, false, false);
                for (bound, beta, best) in [
                    (Bound::Lower, TOLD, mv),
                    (Bound::Exact, TOLD, mv),
                    (Bound::Exact, TOLD + 1, mv),
                    (Bound::Upper, TOLD + 1, mv),
                    (Bound::Lower, TOLD, foreign),
                ] {
                    rig.set(fen);
                    rig.make(first);
                    rig.store(4, TOLD, 3, bound, Some(best), false);
                    assert_eq!(rig.negamax(3, beta - 1, beta, 3), TOLD);
                    let (board, engine) = (&rig.board, &rig.engine);
                    let mut h = 0;
                    if beta == TOLD && best == mv && !is_tactical_move(board, mv) {
                        apply_gravity(&mut h, history_bonus(3 + check) / 2);
                        quiets += 1;
                    }
                    let what = format!("{} after {} in {fen}", move_to_uci(best), move_to_uci(first));
                    let learnt = history_changes(&fresh, engine, side);
                    assert_eq!(learnt.len(), (h != 0) as usize, "{what}");
                    assert!(learnt.iter().all(|c| (c.0.from(), c.0.to()) == (mv.from(), mv.to())), "{what}");
                    let threats = history_threats(&node_threat_maps(board, &engine.search_params), &engine.search_params);
                    assert!(h == 0 || history_score(&engine.history, side, threats, mv) == h as i32, "{what}");
                    assert!(h == 0 || continuation_history_score(engine, board, Some(first), mv) > 0, "{what}");
                    assert!(history_changes(&fresh, engine, side.opposite()).is_empty(), "the wrong side learnt: {what}");
                }
            }
        }
        assert!(quiets > 0);
    });
}

/// The late quiets of nodes three plies deep, up to the first that the rule
/// searches to another depth: it must be one after a slow refutation. An old
/// note of another node must change nothing.
#[test]
fn late_quiets_are_reduced_less_only_after_a_slow_refutation() {
    alone(|| {
        // More than any other term.
        set("LmrSlowRefute1024", 1024);
        let slow = |t: &Tree, before: &[Tried]| {
            before.iter().any(|m| {
                let c = *m.searches.last().unwrap();
                t.nodes[c].kind == Kind::Main && t.nodes[c].fails_high() && t.parts(c).tried.len() > 1
            })
        };
        let (mut less, mut same) = (0, 0);
        let mut rig = Rig::new(QUIET);
        for alpha in [-20, 20, 60] {
            for (fen, _) in POSITIONS {
                rig.set(fen);
                'position: for first in rig.legal() {
                    let [off, on] = [0, 1000].map(|v| {
                        set("OnLmrSlowRefute", v);
                        rig.set(fen);
                        rig.make(first);
                        rig.search.late_reply = [true; MAX_PLY];
                        let in_check = rig.board.is_in_check(rig.board.side_to_move);
                        let eval = if in_check { 0 } else { rig.static_eval() };
                        let nodes = if in_check { Vec::new() } else { record(|| { rig.negamax(3, eval + alpha, eval + alpha + 1, 3); }) };
                        Tree { name: format!("{fen} {}", move_to_uci(first)), nodes }
                    });
                    if off.nodes.is_empty() {
                        continue;
                    }
                    let (p, q) = (off.parts(0), on.parts(0));
                    for i in 0..p.tried.len().min(q.tried.len()) {
                        let (a, b) = (&p.tried[i], &q.tried[i]);
                        assert_eq!(a.mv, b.mv, "{}", off.at(0));
                        let (was, is) = (off.nodes[a.searches[0]].depth, on.nodes[b.searches[0]].depth);
                        if was != is {
                            assert!(slow(&off, &p.tried[..i]) && is > was && i >= 3, "{} ({was} to {is}) in {}", move_to_uci(a.mv), off.at(0));
                            less += 1;
                            continue 'position;
                        }
                        same += (i >= 3) as usize;
                        let told = |t: &Tree, m: &Tried| m.searches.iter().map(|&c| t.nodes[c].score).collect::<Vec<_>>();
                        if told(&off, a) != told(&on, b) {
                            continue 'position;
                        }
                    }
                }
            }
        }
        assert!(less > 20 && same > 20, "{less} {same}");
    });
}

#[test]
fn the_last_two_moves_together_correct_the_eval() {
    alone(|| {
        set("OnCorrPair", 1000);
        let mut rig = Rig::new(QUIET);
        let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
        // Plays the moves as the search does; None is a null move.
        let mut walk = |moves: &[Option<&str>]| {
            rig.set(start);
            let mut idx = rig.search.corr_idx(&rig.board, None, 0);
            for (i, uci) in moves.iter().enumerate() {
                let mv = uci.map(|u| parse_uci_move(&mut rig.board, u).expect("legal move"));
                match mv {
                    Some(mv) => drop(rig.board.make_move(mv)),
                    None => rig.board.side_to_move = rig.board.side_to_move.opposite(),
                }
                // What the parent foresees for the child (OnLmrChildCorr).
                let foreseen = rig.search.pair_after(i, moved_to(&rig.board, mv));
                rig.search.enter_line(&rig.board, mv, i + 1);
                idx = rig.search.corr_idx(&rig.board, mv, i + 1);
                assert_eq!(idx.pair, foreseen);
            }
            idx
        };
        let base = walk(&[Some("e2e4"), Some("e7e5")]);
        let other = walk(&[Some("d2d4"), Some("e7e5")]);
        let longer = walk(&[Some("g1f3"), Some("a7a6"), Some("e2e4"), Some("e7e5")]);
        assert!(base.pair.is_some() && base.pair != other.pair && base.pair == longer.pair && base.cont == other.cont);
        // One move, or a null move in between, is no pair.
        for moves in [&[Some("e2e4")][..], &[Some("e2e4"), None], &[Some("e2e4"), None, Some("d2d4")]] {
            assert_eq!(walk(moves).pair, None);
        }
        // An update moves the eval through the entry of that pair only.
        rig.set(QUIET);
        let board = rig.board.clone();
        update_correction(&mut rig.engine, &board, &base, 8, 250, None, 50, Bound::Exact);
        let without = CorrIdx { pair: None, ..base };
        assert!(corrected_eval(&rig.engine, &base, 0) > corrected_eval(&rig.engine, &without, 0));
        let elsewhere = CorrIdx { pair: other.pair, ..base };
        assert_eq!(corrected_eval(&rig.engine, &elsewhere, 0), corrected_eval(&rig.engine, &without, 0));
        set("OnCorrPair", 0);
        assert_eq!(corrected_eval(&rig.engine, &base, 0), corrected_eval(&rig.engine, &without, 0));
        // Quiescence can run past the ply arrays.
        set("OnCorrPair", 1000);
        rig.search.enter_line(&board, None, MAX_PLY + 40);
        assert_eq!(rig.search.corr_idx(&board, rig.prev, MAX_PLY + 40).pair, None);
    });
}

#[test]
fn the_correction_scale_scales_the_correction() {
    alone(|| {
        let rig = &mut Rig::new(QUIET);
        let idx = CorrIdx::new(&rig.board, None);
        rig.engine.corr.update(&idx, 9, 500);
        let at = |pct| { set("CorrScalePct", pct); rig.engine.corr.correction(&idx) };
        let full = at(100);
        assert!(full > 20 && at(0) == 0 && (at(200) - 2 * full).abs() <= 1 && (at(50) - full / 2).abs() <= 1);
    });
}

#[test]
fn reverse_futility_margin_takes_its_terms_in_order() {
    alone(|| {
        let p = SearchParams::default();
        let plain = |d, improving, full| rfp_margin(&p, d, improving, full, false, None);
        // The usual drop is 100: his eval must fall further than that.
        let his = [(-49, 50), (-50, 50), (-51, 50), (-500, NO_EVAL)];
        assert_eq!(his.map(|(now, before)| opponent_worse(-now, before)), [false, false, true, false]);
        for depth in 1..=RFP_MAX_DEPTH {
            for (improving, full) in [(false, 0), (true, 0), (false, FULL_SPAN), (true, -FULL_SPAN)] {
                let base = plain(depth, improving, full);
                set("OnRfpHist", 1000);
                let m = |h| rfp_margin(&p, depth, improving, full, true, Some(h));
                assert_eq!(m(t::rfp_hist_centre()), base, "neutral at the mean, and OnRfpOppWorse is off");
                assert_eq!(rfp_margin(&p, depth, improving, full, true, None), base);
                assert!(m(-8000) < base && base < m(8000));
                assert_eq!((m(3 * HIST_UNIT), m(-3 * HIST_UNIT)), (m(HIST_UNIT), m(-HIST_UNIT)), "saturates");
                assert!(m(-HIST_UNIT) >= 0);
                let bonus = m(8000) - base;
                // Both: first the percentage, then the points.
                set("OnRfpOppWorse", 1000);
                let quarter = base - base * 25 / 100;
                assert_eq!(rfp_margin(&p, depth, improving, full, true, None), quarter);
                assert_eq!(rfp_margin(&p, depth, improving, full, false, None), base);
                assert_eq!(m(8000), quarter + bonus);
                set("OnRfpHist", 0);
                assert_eq!(m(8000), quarter);
                set("OnRfpOppWorse", 0);
            }
        }
    });
}

/// The cutoff reads the notes of its own ply: `rule` moves the threshold by
/// what `rfp_margin` says, and only with the note that calls for it.
#[test]
fn reverse_futility_cuts_by_the_last_move() {
    alone(|| {
        let mut rig = Rig::new(QUIET);
        let quiet = parse_uci_move(&mut rig.board, "h2h3").unwrap();
        for (rule, history, parent_lead, prev) in [
            ("OnRfpHist", None, 0, true),
            ("OnRfpHist", Some(-HIST_UNIT), 0, true),
            ("OnRfpHist", Some(HIST_UNIT), 0, true),
            ("OnRfpOppWorse", None, 400, true),
            ("OnRfpOppWorse", None, 0, true),
            ("OnRfpOppWorse", None, 400, false),
        ] {
            for offset in [0, 1] {
                ["OnRfpHist", "OnRfpOppWorse"].iter().for_each(|n| set(n, 0));
                set(rule, 1000);
                rig.set(QUIET);
                rig.make(quiet);
                let se = rig.static_eval();
                if !prev {
                    rig.prev = None;
                }
                rig.search.static_evals[2] = -se + parent_lead;
                rig.search.arrivals[3].history = history;
                let worse = rule == "OnRfpOppWorse" && parent_lead > 0 && prev;
                let beta = se - rfp_margin(&rig.engine.search_params, 2, false, fullness(&rig.board), worse, history) + offset;
                let score = rig.negamax(2, beta - 1, beta, 3);
                assert_eq!(rig.search.nodes == 1, offset == 0, "{rule} {history:?} {parent_lead} {prev}");
                assert!(offset == 1 || score == se);
            }
        }
    });
}

/// One legal move each: the child is told the move's history if it is quiet,
/// and nothing after a capture or a check evasion.
#[test]
fn the_move_loop_tells_the_child_about_the_move() {
    alone(|| {
        set("OnRfpHist", 1000);
        for (fen, uci, quiet, expected) in [
            ("8/7p/8/8/8/1k6/8/K7 w - - 0 1", "a1b1", true, Some(1132)),
            ("8/7p/8/8/8/8/p1k5/K7 w - - 0 1", "a1a2", false, None),
            ("7b/7p/8/8/8/1k6/8/K7 w - - 0 1", "a1b1", true, None),
        ] {
            let mut rig = Rig::new(fen);
            let mv = parse_uci_move(&mut rig.board, uci).unwrap();
            let threats = history_threats(&node_threat_maps(&rig.board, &rig.engine.search_params), &rig.engine.search_params);
            apply_history_delta(&mut rig.engine, Color::White, threats, mv, 1132);
            rig.negamax(1, -INF, INF, 1);
            assert_eq!((rig.search.arrivals[2].quiet, rig.search.arrivals[2].history), (quiet, expected), "{fen}");
        }
    });
}

#[test]
fn near_alpha_reads_the_child_s_corrected_eval() {
    alone(|| {
        let mut rig = Rig::new(QUIET);
        // Taught that the side to move is always better than the net says, or not taught.
        let mut depths = |on: i32, taught: i16, above: i32| {
            set("OnLmrChildCorr", on);
            rig.set(MANY_QUIETS);
            let eval = rig.static_eval();
            let mv = parse_uci_move(&mut rig.board, "e1g1").unwrap();
            rig.store(0, eval, 2, Bound::Upper, Some(mv), false);
            // Only the replies' correction: the child is Black's.
            rig.engine.corr.cont[1].fill(taught);
            let nodes = record(|| { rig.negamax(8, eval + above, eval + above + 1, 2); });
            first_depths(&Tree { name: "child".into(), nodes })
        };
        assert_eq!(depths(0, 0, 60), depths(1000, 0, 60));
        // Black's eval is corrected downwards: the moves look better for us, and
        // some within reach of alpha are now reduced less. The move orders agree
        // up to there.
        let mut less = 0;
        for above in [-20, 0, 20, 40, 60, 80] {
            let (off, on) = (depths(0, -1100, above), depths(1000, -1100, above));
            if let Some((a, b)) = off.iter().zip(&on).find(|(a, b)| a != b) {
                assert!(a.0 != b.0 || b.1 > a.1, "{a:?} {b:?}");
                less += (a.0 == b.0) as usize;
            }
        }
        assert!(less > 0 && hits(Rule::LmrChildCorr) > 0);
    });
}

#[test]
fn the_two_rules_of_today_can_be_taken_out() {
    alone(|| {
        let p = SearchParams::default();
        let late = LateQuiet {
            extra: false, gives_check: false, history: 0, cut_node: false, pv_node: true, was_pv: false,
            improving: true, near_alpha: false, tt_capture: false, slow_refute: false,
        };
        let on = late.reduction(5000, 10, &p);
        set("OnLmrPvNode", 0);
        assert_eq!(late.reduction(5000, 10, &p) - on, p.lmr_pv_node_1024);
        // Two captures of the same victim: the extra weight puts the one with the record first.
        let mut rig = Rig::new("6k1/8/8/3p4/2P1P3/8/8/6K1 w - - 0 1");
        let mut first = |on| {
            set("OnCaptureWin", on);
            let mv = parse_uci_move(&mut rig.board, "e4d5").unwrap();
            apply_capture_history_delta(&mut rig.engine, Color::White, &rig.board, mv, 1);
            let maps = node_threat_maps(&rig.board, &rig.engine.search_params);
            let mut moves = rig.legal();
            let p = MovePicker::new(&rig.board, &rig.engine, None, None, None, &[None, None], None, Some(maps), &mut moves);
            p.bufs.good_captures.iter().map(|e| e.score()).max().unwrap()
        };
        assert!(first(1000) > first(0));
    });
}

#[test]
fn half_speed_doubles_the_time_and_nothing_else() {
    alone(|| {
        let mut pace = Instant::now();
        let start = pace;
        thread::sleep(Duration::from_millis(20));
        wait_as_long(&mut pace);
        assert!(start.elapsed() >= Duration::from_millis(40));
        assert!(pace.elapsed() < Duration::from_millis(20));
        let mut nodes = |name: &str, v: i32| {
            set(name, v);
            let mut rig = Rig::new(QUIET);
            rig.deepen(8);
            rig.search.nodes
        };
        let plain = nodes("OnHalfSpeed", 0);
        assert_eq!((nodes("OnHalfSpeed", 1000), nodes("OnNothing", 1000)), (plain, plain));
    });
}
