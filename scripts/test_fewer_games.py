#!/usr/bin/env python3
"""Tests for fewer_games.py (stdlib unittest, a few seconds)."""
import itertools
import math
import os
import random
import statistics
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import fewer_games as fg  # noqa: E402
import sprt  # noqa: E402

GAME = '''[Event "x"]
[Round "{round}"]
[White "{white}"]
[Black "{black}"]
[Result "{result}"]
[FEN "{fen}"]

9. Bg2 {{+1.00/14 0.285s}} O-O {{-0.80/15 0.433s, n=5, sd=0}} 10. Qb3 {{+M5/18 0.774s}} {result}

'''
FEN = "rn2k2r/ppp2ppp/5n2/3q4/3Pp1b1/2P3P1/P2NPP1P/R1BQKB1R w KQkq - 1 9"


def pgn(result_cand_white, result_cand_black, rnd="1", fen=FEN):
    return (GAME.format(round=rnd, white="cand", black="base", result=result_cand_white, fen=fen)
            + GAME.format(round=rnd, white="base", black="cand", result=result_cand_black, fen=fen))


class Parsing(unittest.TestCase):
    def test_pair_is_scored_for_the_candidate(self):
        p, = fg.pair_games(pgn("1-0", "1-0"), "cand")
        self.assertEqual(p["games"], [1.0, 0.0])
        self.assertEqual(fg.pair_score(p), 0.5)
        p, = fg.pair_games(pgn("1/2-1/2", "0-1"), "cand")
        self.assertEqual(fg.pair_score(p), 0.75)

    def test_opening_eval_is_from_whites_view(self):
        p, = fg.pair_games(pgn("1-0", "1-0"), "cand")
        self.assertAlmostEqual(p["eval"], 0.9)
        p, = fg.pair_games(pgn("1-0", "1-0", fen=FEN.replace(" w ", " b ")), "cand")
        self.assertAlmostEqual(p["eval"], -0.9)

    def test_incomplete_pairs_are_dropped(self):
        half = GAME.format(round="2", white="cand", black="base", result="1-0", fen=FEN)
        self.assertEqual(len(list(fg.pair_games(pgn("1-0", "0-1") + half, "cand"))), 1)


class Statistics(unittest.TestCase):
    def test_llr_matches_sprt_script_near_zero(self):
        ptnml = [17, 711, 1437, 681, 22]
        n, mu, var = sprt.stats(ptnml)
        ours = fg.llr(sprt.score_to_elo(mu), n, 0, 5, var * fg.ELO_PER_SCORE ** 2)
        self.assertAlmostEqual(ours, sprt.llr(ptnml, 0, 5), delta=0.05)

    def test_posterior_recovers_a_known_shift(self):
        rng, rows = random.Random(2), []
        for _ in range(300):
            true = rng.gauss(1, 3)
            fixed = rng.gauss(true, 4)
            if fixed > 1:                      # only the good-looking ones get a timed test
                rows.append({"fixed": [fixed, 4 * fg.Z95], "timed": [rng.gauss(true - 3, 2), 2 * fg.Z95]})
        naive = statistics.fmean(r["timed"][0] - r["fixed"][0] for r in rows)
        self.assertLess(naive, -5)             # winner's curse on top of the real -3
        mid = fg.quantiles(fg.transfer_posterior(rows, 1, 3), 1)[1]
        self.assertAlmostEqual(mid, -3, delta=1.0)

    def test_covariates_find_a_planted_signal_and_no_false_one(self):
        rng = random.Random(3)
        groups = {}
        for t in "abcd":
            groups[t] = [{"fen": FEN, "eval": rng.uniform(-2, 2)} for _ in range(1500)]
            for p in groups[t]:
                p["noise"], p["signal"] = rng.gauss(0, 1), p["eval"] + rng.gauss(0, 1)
        self.assertLess(fg.heldout_reduction(groups, "ab", "cd", lambda p: p["noise"]), 0.01)
        self.assertAlmostEqual(fg.heldout_reduction(groups, "ab", "cd", lambda p: p["signal"]), 4 / 7, delta=0.05)

    def test_best_weights_are_effect_over_variance(self):
        stats = {0: (100, 1.0, 0.0, 0.1), 1: (100, 1.0, 1.0, 0.1)}
        self.assertAlmostEqual(fg.weighted_information({0: 0.0, 1: 1.0}, stats), 2.0)
        self.assertAlmostEqual(fg.weighted_information({0: 1.0, 1: 1.0}, stats), 1.0)


class Factorial(unittest.TestCase):
    def test_sprt_error_rates(self):
        rng = random.Random(4)
        accept = [sum(fg.sprt_run(rng, e, 0, 5, 10 ** 6)[0] for _ in range(600)) / 600 for e in (0, 5)]
        self.assertLess(accept[0], 0.08)
        self.assertGreater(accept[1], 0.92)

    def test_complement_design_by_enumeration(self):
        """Over all on/off patterns, A minus B regressed on toggle j gives e_j + half its interactions,
        and the contrast has 1x, 2x and 4x the variance for the three designs."""
        rng, k = random.Random(5), 4
        e, inter = fg.draw_problem(rng, k, "queue", 2.0)

        def value(x):
            return fg.stack_value([j for j in range(k) if x[j]], e, inter)
        rows = list(itertools.product((0, 1), repeat=k))
        for j in range(k):
            contrast = statistics.fmean((2 * x[j] - 1) * (value(x) - value([1 - v for v in x])) for x in rows)
            self.assertAlmostEqual(contrast, e[j] + sum(inter[j]) / 2)
        spread = {"complement": [2 * a - 1 for a in (0, 1)], "vs-main": [0, 1],
                  "independent": [a - b for a in (0, 1) for b in (0, 1)]}
        for design, d in spread.items():
            self.assertAlmostEqual(1 / statistics.pvariance(d), fg.DESIGN_VARIANCE[design])

    def test_eight_rows_are_enough_for_seven_toggles(self):
        """Hadamard rows: every toggle's contrast is free of the others, interactions included."""
        rows = [[1 if bin(r & c).count("1") % 2 == 0 else -1 for c in range(1, 8)] for r in range(8)]
        rng = random.Random(6)
        e, inter = fg.draw_problem(rng, 7, "queue", 2.0)
        for j in range(7):
            total = 0.0
            for s in rows:
                on = [i for i in range(7) if s[i] > 0]
                off = [i for i in range(7) if s[i] < 0]
                total += s[j] * (fg.stack_value(on, e, inter) - fg.stack_value(off, e, inter))
            self.assertAlmostEqual(total / 8, e[j] + sum(inter[j]) / 2)

    def test_factorial_saves_games_without_more_false_accepts(self):
        r = fg.compare_designs(1, 150, 6, "queue", 1.0)
        self.assertLess(r["factorial"]["games"], 0.6 * r["separate"]["games"])
        zero = fg.compare_designs(1, 200, 6, 0, 0.0)["factorial"]
        self.assertLess(zero["accepts"] / 1200, 0.07)


if __name__ == "__main__":
    unittest.main()
