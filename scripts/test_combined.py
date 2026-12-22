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
MAIN = [c["main"] for c in CAL["changes"]]
GUESS = [c["guess"][0] for c in CAL["changes"]]


def record(c, block, a, b, penta, **kw):
    f = cm.form(c, block, 1, a, b, SHA, c["bench"])
    t = dict(ob_lane.STANDARD, id=1, test_mode="GAMES", max_games=c["games_per_test"][block], games=2 * sum(penta),
             dev_options=f["dev_options"], base_options=f["base_options"], dev={"sha": SHA}, base={"sha": SHA},
             dev_network="", base_network="", dev_time_control="10.0+0.10", base_time_control="10.0+0.10",
             uarch_regex=f["uarch_regex"], error=False, finished=True, penta=penta)
    return dict(t, **kw)


def mean_fits(truth, reps, seed, blocks=("1", "2"), pairs=(), c=BATCH, **kw):
    rng = random.Random(seed)
    fits = [cm.fit(cm.simulate(rng, c, truth, blocks=blocks, **kw), pairs) for _ in range(reps)]
    n = len(fits[0]["effect"])
    return fits, [sum(f["effect"][i] for f in fits) / reps for i in range(n)]


class Design(unittest.TestCase):
    def test_balanced_and_separable(self):
        for block in "12":
            rows = [cm.regressors(a, b) for a, b in cm.design(block, CAL)]
            for i in range(4):
                for j in range(4):
                    self.assertEqual(sum(r[i] * r[j] for r in rows), 4 if i == j else 0)

    def test_eight_different_tests(self):
        seen = {frozenset(row) for row in cm.design("1", CAL) + cm.design("2", CAL)}
        self.assertEqual(len(seen), 8)      # no test is another one with the sides swapped

    def test_single_tests_change_one_thing_from_main(self):
        for i, (a, b) in enumerate(cm.design("single", CAL)):
            self.assertEqual([k for k in range(4) if a[k] != b[k]], [i])
            self.assertEqual((a[i], b[i]), (1, 0))
            self.assertIn(tuple(MAIN), (a, b))      # one side is main itself

    def test_dropping_a_change_keeps_the_rest_balanced(self):
        rows = [cm.regressors(a, b) for a, b in cm.without(cm.design("2", BATCH), {2})]
        self.assertEqual([sum(r[i] * r[j] for r in rows) for i, j in ((0, 1), (0, 3), (1, 3), (2, 2))], [0, 0, 0, 0])

    def test_hold_block_separates_the_pair(self):
        for pair in ((0, 1), (3, 1)):
            rows = [cm.regressors(a, b, [pair]) for a, b in cm.design("hold", dict(BATCH, suspect=pair))]
            for i in range(5):
                for j in range(i):
                    self.assertEqual(sum(r[i] * r[j] for r in rows), 0)
                self.assertGreater(sum(r[i] ** 2 for r in rows), 0)


class PlannedBlocks(unittest.TestCase):
    """A verdict needs exactly the planned tests, not just enough of them."""

    def rows(self, c, *blocks):
        return cm.simulate(random.Random(1), c, [0] * 4, blocks=blocks)

    def test_whole_blocks(self):
        got = cm.split_blocks(CAL, self.rows(CAL, "2", "single", "1")[::-1])
        self.assertEqual({k: [r[:2] for r in v] for k, v in got.items()},
                         {k: cm.design(k, CAL) for k in ("single", "1", "2")})
        self.assertEqual(set(cm.split_blocks(BATCH, self.rows(BATCH, "1", "2", "hold"))), {"1", "2", "hold"})

    def test_refuses_repeats_gaps_and_strangers(self):
        one, two = self.rows(CAL, "1"), self.rows(CAL, "2")
        for bad in (one + one, one + one[:1], one[:3], one + two[:3], two, one[:3] + [one[3][1::-1] + one[3][2:]],
                    one + [((1, 0, 0, 0), (0, 0, 0, 0), [1, 1, 1, 1, 1])], []):
            with self.assertRaises(ValueError):
                cm.split_blocks(CAL, bad)

    def test_dropped_change_only_in_a_batch(self):
        for c in (CAL, BATCH):
            one = self.rows(c, "1")
            two = [(a, b, [1] * 5) for a, b in cm.without(cm.design("2", c), {2})]
            mixed = two[:2] + [(a, b, [1] * 5) for a, b in cm.design("2", c)[2:]]
            if c is BATCH:
                self.assertEqual(set(cm.split_blocks(c, one + two)), {"1", "2"})
            else:
                self.assertRaises(ValueError, cm.split_blocks, c, one + two)
            self.assertRaises(ValueError, cm.split_blocks, c, one + mixed)


class KnownTruth(unittest.TestCase):
    TRUTH = [-11.3, -5.5, 1.2, -25.7]

    def test_unbiased_and_honest_intervals(self):
        for c, truth in ((BATCH, self.TRUTH), (CAL, GUESS)):
            fits, mean = mean_fits(truth, 400, 1, c=c)
            for i, t in enumerate(truth):
                self.assertAlmostEqual(mean[i], t, delta=0.6)
                inside = sum(abs(f["effect"][i] - t) < cm.Z95 * f["se"][i] for f in fits) / 400
                self.assertAlmostEqual(inside, 0.95, delta=0.035)
            self.assertAlmostEqual(sum(f["p_fit"] < 0.05 for f in fits) / 400, 0.05, delta=0.035)

    def test_eight_thousand_games_give_four_elo(self):
        fits, _ = mean_fits(self.TRUTH, 20, 2, blocks=("1",))
        for f in fits:
            self.assertEqual(f["games"], 8000)
            for s in f["se"]:
                self.assertLess(cm.Z95 * s, 4.3)

    def test_interaction_adds_half_to_each_and_is_not_misfit(self):
        fits, mean = mean_fits([0, 5, 0, 0], 400, 3, inter={(0, 1): -8})
        for got, want in zip(mean, (-4, 1, 0, 0)):
            self.assertAlmostEqual(got, want, delta=0.5)
        self.assertAlmostEqual(sum(mean), 5 - 8, delta=0.9)
        self.assertAlmostEqual(sum(f["p_fit"] < 0.05 for f in fits) / 400, 0.05, delta=0.035)

    def test_hold_block_measures_the_interaction(self):
        fits, mean = mean_fits([3, 5, 0, -2], 300, 4, blocks=("hold",), pairs=[(0, 1)], inter={(0, 1): -8})
        for got, want in zip(mean, (-1, 1, 0, -2, -8)):
            self.assertAlmostEqual(got, want, delta=0.7)
        self.assertAlmostEqual(sum(abs(f["effect"][4] + 8) < cm.Z95 * f["se"][4] for f in fits) / 300, 0.95, delta=0.04)

    def test_three_way_interaction_shows_as_misfit(self):
        fits, _ = mean_fits([0] * 4, 60, 5, triple={(0, 1, 2): 60})
        self.assertGreater(sum(f["p_fit"] < 0.01 for f in fits), 45)


class Rule(unittest.TestCase):
    REPS = 150

    def passes(self, single=list, match=list):
        rng, n = random.Random(9), 0
        for _ in range(self.REPS):
            e = [rng.gauss(*c["guess"]) for c in CAL["changes"]]
            n += cm.calibration_verdict(CAL, cm.simulate_calibration(rng, CAL, single(e), match(e)))[0]
        return n / self.REPS

    def test_sound_set_up_passes(self):
        self.assertGreater(self.passes(), 0.87)

    def test_every_dead_reversed_or_swapped_switch_is_caught(self):
        for name, single, match in cm.faults(CAL["changes"])[:-1]:
            self.assertLess(self.passes(single, match), 0.10, name)

    def test_chi_square_tail(self):
        for x, df, p in ((3.841, 1, .05), (5.991, 2, .05), (7.815, 3, .05), (9.488, 4, .05), (15.09, 5, .01)):
            self.assertAlmostEqual(cm.chi2_tail(x, df), p, places=3)


class Records(unittest.TestCase):
    PENTA = [2, 27, 110, 83, 3]

    def test_round_trip(self):
        for c in (CAL, BATCH):
            for block in c["games_per_test"]:
                for a, b in cm.design(block, c):
                    penta = [n * c["games_per_test"][block] // 450 for n in self.PENTA]
                    penta[2] += c["games_per_test"][block] // 2 - sum(penta)
                    self.assertEqual(cm.row_from_record(c, record(c, block, a, b, penta)), (a, b, penta))

    def test_refuses_bad_records(self):
        a, b = cm.design("1", CAL)[2]
        good = record(CAL, "1", a, b, self.PENTA)
        cm.row_from_record(CAL, good)
        for change in ({"finished": False}, {"error": True}, {"dev": {"sha": "b" * 40}}, {"games": 448},
                       {"uarch_regex": ""}, {"win_adj": "movecount=3 score=400"}, {"base_time_control": "5.0+0.05"},
                       {"max_games": 1600, "games": 1600},
                       {"dev_options": good["dev_options"].replace(" SwSlowA=1", "")},
                       {"dev_options": good["dev_options"] + " SwNmpGap=1"},
                       {"dev_options": good["dev_options"].replace("Hash=256", "Hash=16")}):
            with self.assertRaises(ValueError, msg=str(change)):
                cm.row_from_record(CAL, dict(good, **change))


if __name__ == "__main__":
    unittest.main()
