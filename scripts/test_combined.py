#!/usr/bin/env python3
"""Offline tests for combined.py on simulated matches with known truth: python3 scripts/test_combined.py"""
import json
import os
import random
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import combined as cm  # noqa: E402
import ob_lane  # noqa: E402

SHA = "a" * 40


def config(name):
    c = json.load(open(os.path.join(HERE, "..", "tests", "combined", name + ".json")))
    return dict(c, sha=SHA)


CAL, BATCH = config("calibration"), config("batch-1")


def record(c, a, b, penta, **kw):
    f = cm.form(c, "1", 1, a, b, SHA, c["bench"])
    t = dict(ob_lane.STANDARD, id=1, test_mode="GAMES", max_games=c["games_per_test"], games=2 * sum(penta),
             dev_options=f["dev_options"], base_options=f["base_options"], dev={"sha": SHA}, base={"sha": SHA},
             dev_network="", base_network="", dev_time_control="10.0+0.10", base_time_control="10.0+0.10",
             uarch_regex=f["uarch_regex"], error=False, finished=True, penta=penta)
    return dict(t, **kw)


def mean_fits(truth, reps, seed, blocks=("1", "2"), pairs=(), c=CAL, **kw):
    rng = random.Random(seed)
    fits = [cm.fit(cm.simulate(rng, c, truth, blocks=blocks, **kw), pairs) for _ in range(reps)]
    n = len(fits[0]["effect"])
    return fits, [sum(f["effect"][i] for f in fits) / reps for i in range(n)]


class Design(unittest.TestCase):
    def test_balanced_and_separable(self):
        for block in "12":
            rows = [cm.regressors(a, b) for a, b in cm.design(block)]
            for i in range(4):
                for j in range(4):
                    self.assertEqual(sum(r[i] * r[j] for r in rows), 4 if i == j else 0)

    def test_eight_different_tests(self):
        seen = {frozenset(row) for row in cm.design("1") + cm.design("2")}
        self.assertEqual(len(seen), 8)      # no test is another one with the sides swapped

    def test_dropping_a_change_keeps_the_rest_balanced(self):
        rows = [cm.regressors(a, b) for a, b in cm.without(cm.design("2"), {2})]
        self.assertEqual([sum(r[i] * r[j] for r in rows) for i, j in ((0, 1), (0, 3), (1, 3), (2, 2))], [0, 0, 0, 0])

    def test_hold_block_separates_the_pair(self):
        for pair in ((0, 1), (3, 1)):
            rows = [cm.regressors(a, b, [pair]) for a, b in cm.design("hold", pair)]
            for i in range(5):
                for j in range(i):
                    self.assertEqual(sum(r[i] * r[j] for r in rows), 0)
                self.assertGreater(sum(r[i] ** 2 for r in rows), 0)


class KnownTruth(unittest.TestCase):
    TRUTH = [-11.3, -5.5, 1.2, -25.7]

    def test_unbiased_and_honest_intervals(self):
        fits, mean = mean_fits(self.TRUTH, 400, 1)
        for i, t in enumerate(self.TRUTH):
            self.assertAlmostEqual(mean[i], t, delta=0.5)
            inside = sum(abs(f["effect"][i] - t) < cm.Z95 * f["se"][i] for f in fits) / 400
            self.assertAlmostEqual(inside, 0.95, delta=0.035)
        self.assertAlmostEqual(sum(f["p_fit"] < 0.05 for f in fits) / 400, 0.05, delta=0.035)

    def test_eight_thousand_games_give_four_elo(self):
        fits, _ = mean_fits(self.TRUTH, 20, 2)
        self.assertEqual(fits[0]["games"], 8000)
        for f in fits:
            for s in f["se"]:
                self.assertLess(cm.Z95 * s, 4.3)

    def test_interaction_adds_half_to_each_and_the_total_is_right(self):
        _, mean = mean_fits([0, 5, 0, 0], 400, 3, inter={(0, 1): -8})
        for got, want in zip(mean, (-4, 1, 0, 0)):
            self.assertAlmostEqual(got, want, delta=0.5)
        self.assertAlmostEqual(sum(mean), 5 - 8, delta=0.9)

    def test_hold_block_measures_the_interaction(self):
        fits, mean = mean_fits([3, 5, 0, -2], 300, 4, blocks=("hold",), pairs=[(0, 1)], c=BATCH, inter={(0, 1): -8})
        for got, want in zip(mean, (-1, 1, 0, -2, -8)):
            self.assertAlmostEqual(got, want, delta=0.7)
        self.assertAlmostEqual(sum(abs(f["effect"][4] + 8) < cm.Z95 * f["se"][4] for f in fits) / 300, 0.95, delta=0.04)

    def test_three_way_interaction_shows_as_misfit(self):
        fits, _ = mean_fits([0] * 4, 60, 5, triple={(0, 1, 2): 60})
        self.assertGreater(sum(f["p_fit"] < 0.01 for f in fits), 45)


class Rule(unittest.TestCase):
    def verdict(self, truth, seed):
        return cm.calibration_verdict(CAL, cm.fit(cm.simulate(random.Random(seed), CAL, truth)))

    def test_passes_on_the_earlier_values(self):
        self.assertGreater(sum(self.verdict(KnownTruth.TRUTH, s)[0] for s in range(50)), 45)

    def test_fails_when_switches_do_nothing(self):
        self.assertEqual(sum(self.verdict([0] * 4, s)[0] for s in range(50)), 0)

    def test_chi_square_tail(self):
        for x, df, p in ((3.841, 1, .05), (5.991, 2, .05), (7.815, 3, .05), (9.488, 4, .05), (15.09, 5, .01)):
            self.assertAlmostEqual(cm.chi2_tail(x, df), p, places=3)


class Records(unittest.TestCase):
    A, B = (1, 0, 1, 0), (0, 1, 0, 1)
    PENTA = [5, 120, 247, 124, 4]

    def test_round_trip(self):
        for c in (CAL, BATCH):
            penta = [n * c["games_per_test"] // 1000 for n in self.PENTA]
            self.assertEqual(cm.row_from_record(c, record(c, self.A, self.B, penta)), (self.A, self.B, penta))

    def test_refuses_bad_records(self):
        good = record(CAL, self.A, self.B, self.PENTA)
        for change in ({"finished": False}, {"error": True}, {"dev": {"sha": "b" * 40}}, {"games": 998},
                       {"uarch_regex": ""}, {"win_adj": "movecount=3 score=400"}, {"base_time_control": "5.0+0.05"},
                       {"dev_options": good["dev_options"].replace(" SwFollowup=1", "")},
                       {"dev_options": good["dev_options"] + " SwNmpGap=1"},
                       {"dev_options": good["dev_options"].replace("Hash=256", "Hash=16")}):
            with self.assertRaises(ValueError, msg=str(change)):
                cm.row_from_record(CAL, dict(good, **change))

    def test_one_block_alone_and_a_part_block(self):
        rows = cm.simulate(random.Random(1), CAL, [0] * 4, blocks=("1",))
        self.assertEqual(cm.fit(rows)["df"], 0)
        with self.assertRaises(ValueError):
            cm.fit(rows[:3])


if __name__ == "__main__":
    unittest.main()
