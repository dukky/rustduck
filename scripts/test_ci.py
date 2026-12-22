#!/usr/bin/env python3
"""Tests for `ci.py ladder` with a faked gh: python3 scripts/test_ci.py"""
import json
import os
import sys
import unittest
from argparse import Namespace
from unittest import mock

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ci  # noqa: E402

SHA = "a" * 40
ANCHORS = len(ci.LADDER_ANCHORS["anchors"].split(","))


class Ladder(unittest.TestCase):
    def play(self, games=None, listed=True, sha="aaaaaaa", ref_sha=SHA, per_anchor=100):
        """Run cmd_ladder; `games` is what the finished run reports. Returns (dispatch inputs, logged rows)."""
        inputs, log = {}, []

        def gh(*args, **_):
            if args[:2] == ("workflow", "run"):
                inputs.update(a.split("=", 1) for a in args if "=" in a)
                return ""
            if args[:2] == ("run", "list"):
                # A newer ladder of somebody else's is always first in the list.
                runs = [{"databaseId": 2, "url": "other", "displayTitle": f"CCRL ladder  seed 1 {SHA}"}]
                if listed:
                    runs.append({"databaseId": 1, "url": "mine",
                                 "displayTitle": f"CCRL ladder  seed {inputs['seed']} {inputs['engine_ref']}"})
                return json.dumps(runs)
            if args[:2] == ("run", "view"):
                return json.dumps({"status": "completed", "conclusion": "success"})
            raise AssertionError(args)

        def git(*args):
            return SHA if args[0] == "rev-parse" else f"{ref_sha}\trefs/heads/main"

        def download(run_id, *_):
            self.assertEqual(run_id, 1)
            return {"rating": 3700.0, "ci": [3690.0, 3710.0],
                    "games": per_anchor * ANCHORS if games is None else games}

        args = Namespace(ref="main", games=per_anchor, tc="120+1", sha=sha, normalise="loaded", tb=True)
        with mock.patch.multiple(ci, gh=gh, git=git, download_json=download,
                                 append_log=lambda name, row: log.append(row)), \
                mock.patch.object(ci.time, "sleep"), mock.patch("builtins.print"):
            try:
                ci.cmd_ladder(args)
            except SystemExit as e:
                self.assertEqual(log, [])
                return inputs, str(e)
        return inputs, log

    def test_logs_its_own_run_under_the_full_sha(self):
        inputs, log = self.play()
        self.assertEqual(inputs["engine_ref"], SHA)
        self.assertEqual((inputs["normalise"], inputs["tb"]), ("loaded", "true"))
        self.assertEqual([(r["url"], r["sha"], r["seed"]) for r in log], [("mine", SHA, inputs["seed"])])

    def test_without_sha_measures_the_branch_on_github(self):
        inputs, log = self.play(sha="", ref_sha="b" * 40)
        self.assertEqual((inputs["engine_ref"], log[0]["sha"]), ("b" * 40, "b" * 40))

    def test_unknown_branch_is_not_dispatched(self):
        inputs, error = self.play(sha="", ref_sha="")
        self.assertEqual(inputs, {})
        self.assertIn("no commit", error)

    def test_only_another_run_listed(self):
        self.assertIn("could not find", self.play(listed=False)[1])

    def test_short_run_is_not_logged(self):
        self.assertIn("not logged", self.play(games=100 * ANCHORS - 2)[1])

    def test_uneven_games_are_not_dispatched(self):
        self.assertEqual(self.play(per_anchor=50)[0], {})


if __name__ == "__main__":
    unittest.main()
