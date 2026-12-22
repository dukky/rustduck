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


def record(c, block, row, test_id, penta=None, **kw):
    """An API record of a finished, clean test."""
    f = cm.plan_forms(c, block)[row - 1]
    pairs = c["games_per_test"][block] // 2
    penta = penta or [1, pairs // 4, pairs - 2 * (pairs // 4) - 2, pairs // 4, 1]
    side = {"sha": c["sha"], "bench": c["bench"]}
    t = dict(ob_lane.STANDARD, id=test_id, info=f["info"], test_mode="GAMES", max_games=c["games_per_test"][block],
             games=2 * sum(penta), penta=penta, dev=side, base=side, dev_options=f["dev_options"],
             base_options=f["base_options"], dev_network="", base_network="", dev_time_control="10.0+0.10",
             base_time_control="10.0+0.10", uarch_regex=f["uarch_regex"], isa_regex=f["isa_regex"],
             error=False, finished=True, approved=True, deleted=False)
    return dict(t, **kw)


def played(c, *blocks):
    """(manifest, records) of whole blocks."""
    tests = [{"block": b, "row": n, "id": 100 + 10 * i + n} for i, b in enumerate(blocks) for n in (1, 2, 3, 4)]
    return ({"design": cm.design_digest(c), "tests": tests}, [record(c, e["block"], e["row"], e["id"]) for e in tests])


def mean_fits(truth, reps, seed, blocks=("1", "2"), c=BATCH, **kw):
    rng = random.Random(seed)
    fits = [cm.fit(cm.simulate(rng, c, truth, blocks=blocks, **kw)) for _ in range(reps)]
    n = len(fits[0]["effect"])
    return fits, [sum(f["effect"][i] for f in fits) / reps for i in range(n)]


class Design(unittest.TestCase):
    def test_balanced_and_separable(self):
        for block in "12":
            rows = [[p - q for p, q in zip(a, b)] for a, b in cm.design(block, CAL)]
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


class PlannedTests(unittest.TestCase):
    """A result needs exactly the submitted tests of whole blocks, each as planned."""

    def refused(self, c, manifest, records, words):
        with self.assertRaisesRegex(ValueError, words):
            cm.blocks_from_records(c, manifest, records)

    def test_whole_blocks_in_any_order(self):
        for c, blocks in ((CAL, ("single", "1", "2")), (BATCH, ("1", "2")), (CAL, ("single",))):
            manifest, records = played(c, *blocks)
            got = cm.blocks_from_records(c, manifest, records[::-1])
            self.assertEqual({b: [r[:2] for r in v] for b, v in got.items()}, {b: cm.design(b, c) for b in blocks})

    def test_missing_repeated_or_foreign_tests(self):
        manifest, records = played(CAL, "1", "2")
        tests = manifest["tests"]
        self.refused(CAL, manifest, records[:-1], "not the submitted")
        self.refused(CAL, manifest, records + records[:1], "not the submitted")
        self.refused(CAL, manifest, records[:-1] + [dict(records[-1], id=999)], "not the submitted")
        self.refused(CAL, dict(manifest, tests=tests[:-1]), records[:-1], "whole blocks")
        self.refused(CAL, dict(manifest, tests=tests[:4] + tests[:4]), records[:4], "whole blocks")
        self.refused(CAL, dict(manifest, tests=[]), [], "whole blocks")

    def test_block_1_played_twice_is_not_block_2(self):
        manifest, records = played(CAL, "1", "2")
        again = [dict(record(CAL, "1", n, e["id"])) for n, e in zip((1, 2, 3, 4), manifest["tests"][4:])]
        self.refused(CAL, manifest, records[:4] + again, "another block or row")

    def test_config_changed_after_submission(self):
        manifest, records = played(CAL, "1")
        self.refused(dict(CAL, rule=dict(CAL["rule"], min_p_fit=0)), manifest, records, "config changed")

    def test_left_out_changes_are_refused(self):
        """Review, 22 Dec: tests with one or two changes off on both sides crashed the block
        matching, or were pooled with tests in another context. They are not part of any plan."""
        for gone in ((2,), (0, 1)):
            manifest, records = played(BATCH, "1", "2")
            for t in records[4:]:
                for i in gone:
                    c = BATCH["changes"][i]
                    t.update({k: t[k].replace(c["on"], c["off"]) for k in ("dev_options", "base_options")})
            self.refused(BATCH, manifest, records, "_options")

    def test_the_reviewers_bad_record(self):
        """Review, 22 Dec: five pairs, bench 0 and a deleted test counted as a finished row."""
        manifest, records = played(CAL, "1")
        bad = record(CAL, "1", 1, 101, [1] * 5, games=450, deleted=True, dev={"sha": SHA, "bench": 0},
                     base={"sha": SHA, "bench": 0})
        found = cm.record_problems(CAL, manifest["tests"][0], bad)
        for word in ("deleted", "dev bench", "base bench", "pair counts hold 10 games"):
            self.assertTrue(any(word in f for f in found), word)
        self.refused(CAL, manifest, [bad] + records[1:], "test 101")

    def test_every_kind_of_bad_record(self):
        entry = {"block": "1", "row": 3, "id": 7}
        good = record(CAL, "1", 3, 7)
        self.assertEqual(cm.record_problems(CAL, entry, good), [])
        over = [2, 30, 170, 40, 3]
        self.assertEqual(cm.record_problems(CAL, entry, dict(good, penta=over, games=490)), [])
        for change in ({"finished": False}, {"error": True}, {"deleted": True}, {"approved": False}, {"games": 448},
                       {"dev": {"sha": "b" * 40, "bench": 121535}}, {"base": {"sha": SHA, "bench": 1}},
                       {"uarch_regex": ""}, {"win_adj": "movecount=3 score=400"}, {"base_time_control": "5.0+0.05"},
                       {"max_games": 1600}, {"penta": [1, 2, 3, 4]}, {"penta": [-1, 60, 107, 58, 1]},
                       {"penta": [1.0, 56.0, 111.0, 56.0, 1.0]}, {"penta": None}, {"penta": [0, 0, 225, 0, 0]},
                       {"penta": [100, 200, 300, 200, 100], "games": 1800}, {"test_mode": "SPRT"},
                       {"dev_options": good["base_options"], "base_options": good["dev_options"]},
                       {"dev_options": good["dev_options"].replace(" SwSlowA=1", "")},
                       {"dev_options": good["dev_options"].replace("Hash=256", "Hash=16")}):
            self.assertNotEqual(cm.record_problems(CAL, entry, dict(good, **change)), [], change)


class Server:
    """Stands in for OpenBench; `lose` drops the connection after that many created tests."""
    MAX_ACTIVE = 4

    def __init__(self, lose=None):
        self.tests, self.lose = [], lose

    def active_tests(self):
        return list(self.tests)

    def submit(self, f):
        self.tests.append({"id": 50 + len(self.tests), "info": f["info"], "priority": 0})
        if self.lose == len(self.tests):
            self.lose = None
            raise OSError("connection lost")


class Submission(unittest.TestCase):
    def test_records_ids_and_rows(self):
        server, saved = Server(), []
        manifest = {"design": cm.design_digest(CAL), "tests": []}
        cm.submit_block(CAL, "1", manifest, lambda m: saved.append(len(m["tests"])), server)
        self.assertEqual([(e["block"], e["row"], e["id"]) for e in manifest["tests"]],
                         [("1", 1, 50), ("1", 2, 51), ("1", 3, 52), ("1", 4, 53)])
        self.assertEqual(saved, [1, 2, 3, 4])

    def test_interrupted_submission_gives_no_result_and_resumes_without_duplicates(self):
        server = Server(lose=3)
        manifest = {"design": cm.design_digest(CAL), "tests": []}
        with self.assertRaises(OSError):
            cm.submit_block(CAL, "1", manifest, lambda m: None, server)
        self.assertEqual(len(manifest["tests"]), 2)
        with self.assertRaisesRegex(ValueError, "whole blocks"):
            cm.blocks_from_records(CAL, manifest, [record(CAL, "1", n, 49 + n) for n in (1, 2)])
        cm.submit_block(CAL, "1", manifest, lambda m: None, server)
        self.assertEqual(len(server.tests), 4)
        self.assertEqual(sorted((e["row"], e["id"]) for e in manifest["tests"]), [(1, 50), (2, 51), (3, 52), (4, 53)])

    def test_respects_the_lane_limit(self):
        server = Server()
        server.tests = [{"id": 1, "info": "other", "priority": 0}]
        with self.assertRaisesRegex(ValueError, "limit"):
            cm.submit_block(CAL, "1", {"design": "", "tests": []}, lambda m: None, server)
        self.assertEqual(len(server.tests), 1)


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


class Joint(unittest.TestCase):
    def test_uses_the_whole_covariance(self):
        # Two gaps of 1 with variance 1 and correlation 0.5: d'C^-1 d = 4/3, not 2.
        self.assertAlmostEqual(cm.joint([1, 1], [[1, .5], [.5, 1]]), 4 / 3)
        self.assertAlmostEqual(cm.joint([1, -1], [[1, .5], [.5, 1]]), 4)

    def test_combined_effects_are_correlated_and_the_p_value_is_honest(self):
        rng, low = random.Random(4), 0
        for _ in range(500):
            blocks = cm.simulate_calibration(rng, CAL, GUESS)
            low += cm.calibration_verdict(CAL, blocks)[3] < 0.05
        self.assertNotAlmostEqual(cm.fit(blocks["1"] + blocks["2"])["cov"][0][3], 0, places=3)
        self.assertAlmostEqual(low / 500, 0.05, delta=0.03)


class Batch(unittest.TestCase):
    def test_blocked_until_released(self):
        self.assertTrue(BATCH["blocked"])


if __name__ == "__main__":
    unittest.main()
