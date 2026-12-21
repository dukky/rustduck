#!/usr/bin/env python3
"""Offline tests for ob_lane.py: python3 scripts/test_ob_lane.py"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ob_lane  # noqa: E402

DEV, BASE = ("a" * 40, 111), ("b" * 40, 222)


def record(**kw):
    """An API record for a finished, standard screen that passed."""
    (lo, hi), alpha, beta = ob_lane.KINDS["screen"]
    t = dict(ob_lane.STANDARD, id=1, test_mode="SPRT", elolower=lo, eloupper=hi, alpha=alpha, beta=beta,
             dev_time_control="10.0+0.10", base_time_control="10.0+0.10", dev_network="", base_network="",
             dev={"sha": DEV[0], "bench": 111}, base={"sha": BASE[0], "bench": 222},
             currentllr=2.3, games=2564, penta=[14, 257, 613, 373, 25], error=False,
             finished=True, passed=True, failed=False, deleted=False, approved=True,
             creation="c", updated="u", info="i")
    t.update(kw)
    return t


class Form(unittest.TestCase):
    def test_pinned_and_standard(self):
        f = ob_lane.build_form("screen", DEV, BASE, "x")
        self.assertEqual((f["dev_branch"], f["base_branch"]), (DEV[0], BASE[0]))
        self.assertEqual((f["dev_bench"], f["base_bench"]), ("111", "222"))
        self.assertEqual(f["test_bounds"], "[0.00, 10.00]")
        self.assertEqual(f["priority"], "0")
        self.assertIn("Hash=256", f["dev_options"])

    def test_confidence_is_beta_then_alpha(self):
        old = ob_lane.KINDS["screen"]
        ob_lane.KINDS["screen"] = ((0.0, 10.0), 0.05, 0.10)
        try:
            self.assertEqual(ob_lane.build_form("screen", DEV, BASE, "")["test_confidence"], "[0.10, 0.05]")
        finally:
            ob_lane.KINDS["screen"] = old


class Verdict(unittest.TestCase):
    def test_pass(self):
        r = ob_lane.verdict_row(record())
        self.assertEqual((r["status"], r["kind"], r["standard"], r["drift"]), ("H1", "screen", True, []))
        self.assertAlmostEqual(r["elo_logistic"][0], 18.7, places=1)

    def test_stopped_by_hand_is_not_a_pass(self):
        self.assertEqual(ob_lane.verdict_row(record(passed=False))["status"], "stopped")

    def test_green_fixed_games_test_is_not_a_pass(self):
        r = ob_lane.verdict_row(record(test_mode="GAMES", elolower=0.0, eloupper=0.0, alpha=0.0, beta=0.0))
        self.assertEqual((r["status"], r["standard"]), ("no-sprt", False))

    def test_drift_is_named(self):
        r = ob_lane.verdict_row(record(dev_options="Threads=1 Hash=16", priority=2, error=True))
        self.assertEqual(r["drift"], ["priority", "dev_options", "crash or illegal move"])


class Lane(unittest.TestCase):
    def test_limit_and_priority(self):
        self.assertEqual(ob_lane.lane_problems([record()] * 3), [])
        self.assertEqual(len(ob_lane.lane_problems([record()] * 4)), 1)
        self.assertEqual(len(ob_lane.lane_problems([record(priority=1)])), 1)


if __name__ == "__main__":
    unittest.main()
