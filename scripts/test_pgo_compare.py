"""Check the local speed gate without measuring a real engine."""
import subprocess
import tempfile
import unittest
from pathlib import Path


SCRIPT = Path(__file__).with_name("pgo-compare.sh")
ENGINE = """#!/bin/sh
read -r command
cat >/dev/null
case "$command" in
bench)
  echo 'Nodes searched  : 100'
  echo 'Nodes searched  : 200'
  echo 'Evals hashed    : 42'
  echo 'Eval hash       : 1234567890abcdef'
  echo 'NNUE evals      : 42'
  echo 'NNUE eval hash  : 1122334455667788'
  exit 0 ;;
'bench 13')
  echo 'Nodes searched  : 140'
  echo 'Nodes/second    : 1234' ;;
*) exit 1 ;;
esac
"""


class SpeedCheck(unittest.TestCase):
    def compare(self, candidate, base=ENGINE):
        with tempfile.TemporaryDirectory() as tmp:
            paths = [Path(tmp) / name for name in ("base", "candidate")]
            for path, body in zip(paths, (base, candidate)):
                path.write_text(body)
                path.chmod(0o700)
            return subprocess.run(["bash", SCRIPT, *paths, "2", "13", "0"],
                                  text=True, capture_output=True, timeout=10)

    def test_identical(self):
        result = self.compare(ENGINE)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("gain +0.00%", result.stdout)

    def test_bad_evidence(self):
        for original, replacement in [
            ("100", "101"), ("200", "201"), ("140", "141"),
            ("1122334455667788", "1122334455667789"), ("42", "43"),
            ("exit 0", "exit 1"), ("Nodes/second", "missing"),
        ]:
            with self.subTest(field=original):
                result = self.compare(ENGINE.replace(original, replacement))
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn("gain ", result.stdout)

    def test_matching_incomplete_results_do_not_pass(self):
        for key in ("NNUE eval hash", "Evals hashed", "Eval hash", "Nodes searched"):
            with self.subTest(field=key):
                broken = ENGINE.replace(key, "missing")
                self.assertNotEqual(self.compare(broken, broken).returncode, 0)


if __name__ == "__main__":
    unittest.main()
