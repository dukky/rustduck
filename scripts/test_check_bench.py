#!/usr/bin/env python3
"""Tests for check_bench.py on a throwaway repository: python3 scripts/test_check_bench.py"""
import os
import subprocess
import sys
import tempfile
import unittest

SCRIPT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "check_bench.py")


class CheckBench(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.dir = tmp.name
        self.git("init", "-q")
        self.engine = os.path.join(self.dir, "engine")
        with open(self.engine, "w") as fh:
            fh.write("#!/bin/sh\necho 'Nodes searched  : 100'\n")
        os.chmod(self.engine, 0o755)

    def git(self, *args):
        ident = ["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"]
        return subprocess.run(["git", *ident, *args], cwd=self.dir, check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, message):
        self.git("commit", "-q", "--allow-empty", "-m", message)
        return self.git("rev-parse", "HEAD")

    def check(self, *args):
        res = subprocess.run([sys.executable, SCRIPT, "--engine", self.engine, *args], cwd=self.dir,
                             capture_output=True, text=True)
        return res.returncode, res.stdout + res.stderr

    def test_own_trailer_must_match(self):
        good, bad = self.commit("a\n\nBench: 100"), self.commit("b\n\nBench: 99")
        for mode in ("fail", "own"):
            self.assertEqual(self.check("--rev", good, "--mismatch", mode)[0], 0)
            code, text = self.check("--rev", bad, "--mismatch", mode)
            self.assertEqual(code, 1)
            self.assertIn("'Bench: 99' but the engine searched 100", text)
        code, text = self.check("--rev", bad, "--mismatch", "warn")
        self.assertEqual(code, 0)
        self.assertIn("::warning::", text)

    def test_own_only_warns_about_an_older_trailer(self):
        self.commit("a\n\nBench: 99")
        self.commit("no trailer")
        self.assertEqual(self.check()[0], 1)
        code, text = self.check("--mismatch", "own")
        self.assertEqual(code, 0)
        self.assertIn("::warning::", text)

    def test_no_trailer_at_all(self):
        self.commit("a")
        self.assertEqual(self.check("--mismatch", "own")[0], 0)


if __name__ == "__main__":
    unittest.main()
