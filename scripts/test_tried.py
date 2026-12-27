#!/usr/bin/env python3
"""Offline tests for tried.py: python3 scripts/test_tried.py"""
import json
import os
import re
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tried  # noqa: E402

PAT = re.compile("histprune", re.I)


def ob(**kw):
    t = dict(id=7, deleted=False, approved=True, finished=True, passed=False, failed=False, test_mode="GAMES",
             dev={"name": "search-histprune", "sha": "a" * 40, "bench": 1}, base={"name": "main"},
             dev_time_control="N=200000", base_time_control="N=200000", dev_options="Threads=1 Hash=256",
             base_options="Threads=1 Hash=256", info="histprune check", games=2564,
             penta=[14, 257, 613, 373, 25], creation="2026-12-21 23:38:18+00:00")
    t.update(kw)
    return t


class Queue(unittest.TestCase):
    def test_every_result_kept(self):
        lines = [json.dumps(r) for r in (
            {"branch": "search-depth-histprune", "outcome": "rejected", "mode": "stcm", "elo": 1.96,
             "elo_ci95": [-0.55, 4.48], "games": 20160, "logged_at": "2026-12-06T22:00:00Z", "verdict": "inconclusive"},
            {"branch": "search-depth-histprune", "outcome": "rejected", "mode": "stcm", "elo": 0.3,
             "elo_ci95": [-1.9, 2.4], "games": 27072, "logged_at": "2026-12-07T22:00:00Z", "verdict": "H0"},
            {"branch": "search-depth-histprune", "outcome": "dispatched", "logged_at": "2026-12-07T01:00:00Z"},
            {"branch": "other", "outcome": "merged", "elo": 5})] + ["not json"]
        rows = tried.queue_rows(lines, PAT)
        self.assertEqual([r["elo"] for r in rows], ["+2.0", "+0.3"])
        self.assertEqual(rows[0]["iv"], "[-0.6, +4.5]")
        self.assertEqual(rows[1]["games"], 27072)

    def test_missing_interval_is_said(self):
        rows = tried.queue_rows([json.dumps({"branch": "x-histprune", "outcome": "merged", "elo": 3.0})], PAT)
        self.assertEqual(rows[0]["iv"], "[no interval logged]")


class OpenBench(unittest.TestCase):
    def test_fixed_node_and_hash_marked(self):
        r = tried.ob_rows([ob()], PAT)[0]
        self.assertIn("FIXED-NODE N=200,000", r["extra"])
        self.assertIn("Hash=256", r["extra"])
        self.assertRegex(r["iv"], r"^\[[-+0-9.]+, [-+0-9.]+\]$")
        self.assertEqual(r["games"], 2564)

    def test_timed_and_differing_hash(self):
        r = tried.ob_rows([ob(dev_time_control="10.0+0.10", base_options="Hash=16")], PAT)[0]
        self.assertIn("timed 10.0+0.10", r["extra"])
        self.assertIn("Hash dev 256 / base 16", r["extra"])

    def test_filters_and_status(self):
        self.assertEqual(tried.ob_rows([ob(deleted=True), ob(info="x", dev={"name": "zzz"}, base={"name": "main"})], PAT), [])
        self.assertEqual(tried.ob_rows([ob(test_mode="SPRT", finished=True, passed=True)], PAT)[0]["outcome"], "H1")
        self.assertEqual(tried.ob_rows([ob(finished=False)], PAT)[0]["outcome"], "running")

    def test_no_pentanomial_no_elo(self):
        self.assertEqual(tried.ob_rows([ob(penta=[0, 0, 0, 0, 0])], PAT)[0]["elo"], "-")

    def test_fetch_with_fake_server(self):
        def get(path):
            if path == "/index/":
                return "/test/2 /test/1"
            i = int(re.search(r"workload/(\d+)", path).group(1))
            if i > 2:
                raise ValueError("no such test")
            return json.dumps({"info": ob(id=i)})
        infos, why = tried.fetch_ob(get)
        self.assertIsNone(why)
        self.assertEqual(sorted(t["id"] for t in infos), [1, 2])

    def test_unreachable_says_so(self):
        def get(path):
            raise OSError("timed out")
        infos, why = tried.fetch_ob(get)
        self.assertIsNone(infos)
        self.assertIn("timed out", why)


class Audit(unittest.TestCase):
    def test_entry_found_and_branch_flagged(self):
        text = ("| Claim | Where | Verdict | Evidence | Fix |\n|---|---|---|---|---|\n"
                "| `search-qs-caphist` stopped | plan | overstated | e | f |\n| other | p | holds | e | f |\n")
        with tempfile.NamedTemporaryFile("w", suffix=".md", delete=False) as f:
            f.write(text)
        try:
            hits = tried.audit_entries(re.compile("caphist"), {"search-qs-caphist"}, f.name)
        finally:
            os.unlink(f.name)
        self.assertEqual(len(hits), 1)
        self.assertEqual((hits[0][1], hits[0][3]), ("overstated", True))
        self.assertEqual(tried.audit_entries(PAT, set(), "/nonexistent"), [])


class Docs(unittest.TestCase):
    def test_short_docs_do_not_use_up_the_limit(self):
        here = os.getcwd()
        with tempfile.TemporaryDirectory() as d:
            os.chdir(d)
            try:
                os.makedirs("docs/archive")
                for f, n in (("plan.md", 5), ("docs/closed-ideas.md", 5), (tried.PLAN_FULL, 3), ("docs/a.md", 3)):
                    with open(f, "w", encoding="utf-8") as h:
                        h.write("an lmp idea, lmp again\n" * n)
                files = tried.doc_files()
                self.assertEqual(files, ["plan.md", "docs/closed-ideas.md", tried.PLAN_FULL, "docs/a.md"])
                hits, cut = tried.doc_hits(re.compile("lmp"), files, limit=4)
                self.assertTrue(cut)
                self.assertEqual(len(hits), 5 + 5 + 4)
                self.assertTrue(hits[-1].startswith("docs/a.md:1:"))
                self.assertEqual(tried.doc_hits(re.compile("zzz"), files), ([], False))
            finally:
                os.chdir(here)


if __name__ == "__main__":
    unittest.main()
