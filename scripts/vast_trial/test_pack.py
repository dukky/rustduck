#!/usr/bin/env python3
"""Offline tests of pack.py: a pretend Vast; the machine's side is a real bash here (Linux only)."""
import base64
import contextlib
import io
import json
import subprocess
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import pack  # noqa: E402
import test_trial  # noqa: E402
import trial as T  # noqa: E402

BIG = test_trial.OFFER | {"gpu_name": "RTX 5090", "gpu_ram": 32607, "duration": 1e7, "inet_down": 2000, "min_bid": 0.3, "machine_id": 5, "gpu_max_power": 600}


class Shell:
    pubkey = "ssh-ed25519 AAAA pack"

    def __init__(self, case, minutes=20, code="0", dead=None):
        self.c, self.minutes, self.code, self.dead, self.at, self.begun = case, minutes, code, dead, None, None

    def connect(self, inst):
        self.at = ("h", 1)
        return True

    def cmd(self, at, c):
        return ["ssh", c]

    def put(self, folder, names, timeout):
        return True

    def run(self, command, timeout=60):
        if "armed" in command:
            return 0, f"{int(T.now())}\n{int(T.now())}\n"
        if "job.sh &&" in command:
            self.begun = T.now()
            return 0, ""
        if self.dead and T.now() - self.begun > self.dead:
            return 255, ""
        over, first = T.now() - self.begun > self.minutes * 60, "tail -c +1 " in command
        return 0, (self.code if over else "") + "\n" + (base64.b64encode(b"line\n").decode() if first else "")


class Case(test_trial.Case):
    def setUp(self):
        super().setUp()
        self.keep = T.STATE, T.Api, pack.FOLDER, pack.kb64a_pull.fetch
        T.STATE, pack.FOLDER = self.dir / "state", self.dir / "pack-5090"
        T.STATE.mkdir()
        (pack.FOLDER / "data").mkdir(parents=True)
        for x in ("build.sh", "run.sh"):
            (pack.FOLDER / x).write_text("true")
        base, api = self.vast.base, T.Api
        T.Api = lambda key: api(key, base)
        key = self.dir / "key"
        key.write_text("secret-key\n")
        key.chmod(0o600)
        self.key_file = key
        self.credit = 6.67
        real = self.vast.answer
        self.vast.answer = lambda m, p, *a: (200, {"credit": self.credit}) if p.startswith("/v0/users/current") else real(m, p, *a)
        self.vast.offers = [dict(BIG), BIG | {"id": 12, "machine_id": 110783, "min_bid": 0.05}, BIG | {"id": 13, "machine_id": 6, "min_bid": 0.2, "gpu_max_power": 450}]
        pack.kb64a_pull.fetch = lambda ssh, folder, name, out: (out / name).write_text("r")

    def tearDown(self):
        T.STATE, T.Api, pack.FOLDER, pack.kb64a_pull.fetch = self.keep
        super().tearDown()

    def go(self, rent=True, shell=None, **kw):
        a = type("A", (), {"key_file": self.key_file, "rent": rent, "machine": None} | kw)
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            rc = pack.run(a, make_shell=lambda f: shell or Shell(self), watchdog=self.dog)
        return rc, out.getvalue()

    def test_good_run(self):
        t = self.t
        rc, text = self.go()
        order = next(b for m, p, b in self.vast.log if m == "PUT" and "/asks/" in p)
        self.assertEqual((rc, self.vast.machines, self.dogs[0].ended, order["price"], order["disk"], order["label"][:9]), (0, {}, True, 0.45, 20, "gpu-pack-"), text)
        self.assertIn("/v0/asks/11/", [p.rstrip("/") + "/" for m, p, _ in self.vast.log if m == "PUT"])      # full power first; never the training run's host
        self.assertIn("line\n", text)
        self.assertLess(self.t - t, 45 * 60)
        self.assertLess(sum(json.loads((T.STATE / "ledger-pack.json").read_text()).values()), 0.5)

    def test_dry_run(self):
        self.assertIn("Dry run", self.go(rent=False)[1])
        self.assertFalse([1 for m, p, _ in self.vast.log if m in ("PUT", "DELETE")])

    def test_always_destroyed(self):
        for name, shell in (("endless", Shell(self, minutes=1e6)), ("silent", Shell(self, dead=300)), ("failed", Shell(self, code="12"))):
            with self.subTest(name):
                t = self.t
                (T.STATE / "ledger-pack.json").unlink(missing_ok=True)
                rc, text = self.go(shell=shell)
                self.assertEqual((rc, self.vast.machines, self.dogs[-1].ended), (1, {}, True), text)
                self.assertLess(self.t - t, 45 * 60)
                T.sleep(2)
                (T.STATE / "results-pack").rename(self.dir / name)

    def test_paused_machine_ends_it(self):
        old, t = self.tick, self.t

        def tick(s):
            old(s)
            for m in self.vast.machines.values():
                m["actual_status"] = "exited" if self.t - t > 600 else "running"
        T.sleep = tick
        rc, text = self.go()
        self.assertEqual((rc, self.vast.machines), (1, {}))
        self.assertIn("taken away", text)
        self.assertLess(self.t - t, 720)

    def test_signal_and_refusals(self):
        shell = Shell(self)
        real = shell.run
        shell.run = lambda c, timeout=60: (_ for _ in ()).throw(T.Interrupted("signal 2")) if "job.rc" in c and "tail" in c else real(c, timeout)
        self.assertEqual((self.go(shell=shell)[0], self.vast.machines), (1, {}))
        (T.STATE / "results-pack").rename(self.dir / "r1")
        (T.STATE / "ledger-pack.json").unlink()
        self.vast.faults["taken"] = 1
        rc, text = self.go()
        self.assertEqual((rc, self.vast.machines), (0, {}), text)
        self.assertEqual(sorted(json.loads((T.STATE / "ledger-pack.json").read_text()).values())[0], 0)

    def test_money(self):
        self.credit = 5.0
        self.assertIn("No suitable", self.go()[1])          # the training run's money
        self.credit = 6.67
        self.vast.offers = [BIG | {"min_bid": 0.52}]
        rc, text = self.go(rent=False)
        self.assertEqual(rc, 1, text)
        self.vast.offers = [BIG | {"min_bid": 0.45}]        # 1.5 times does not fit; less does
        self.assertIn("bid 0.495", self.go(rent=False)[1])

    def test_job_on_a_real_shell(self):
        if sys.platform != "linux":
            self.skipTest("Linux")
        box = self.dir / "box"
        (box / "pack-5090/bin").mkdir(parents=True)
        (box / "bin").mkdir()
        for n in ("nvidia-smi", "apt-get", "lscpu", "nvcc"):
            (box / "bin" / n).write_text("#!/bin/bash\ncase \"$*\" in *lms*) while :; do echo '500, 2800, 30000, 99'; sleep 0.1; done;; *) echo $0;; esac\n")
        (box / "pack-5090/build.sh").write_text("#!/bin/bash\necho built\n")
        (box / "pack-5090/run.sh").write_text("#!/bin/bash\necho \"== new is fastest with 4096 games: 9 M nodes/s\" >> results.txt; echo $TOTAL $TRY $LONG\n")
        (box / "pack-5090/bin/new").write_text("#!/bin/bash\nsleep 1; echo \"RESULT mnps=9 $*\"\n")
        for f in [*(box / "bin").iterdir(), *(box / "pack-5090").glob("*.sh"), box / "pack-5090/bin/new"]:
            f.chmod(0o755)
        text = pack.JOB.replace("/root/trial", str(box)).replace("$(ls /usr/local/cuda*/bin/nvcc | head -1)", "nvcc")
        r = subprocess.run(["bash", "-c", text], capture_output=True, text=True, env={"PATH": f"{box}/bin:/usr/bin:/bin"}, timeout=60)
        got = (box / "pack-5090/results.txt").read_text()
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("1200 20 60", r.stdout)
        self.assertIn("--nodes 10000 --lanes 4096 --budget 1 --seconds 120", got)
        self.assertIn("--nodes 5000 --lanes 4096 --budget 1 --seconds 180", got)


def load_tests(loader, tests, pattern):
    s = unittest.TestSuite()
    s.addTests(Case(n) for n in Case.__dict__ if n.startswith("test_"))
    return s


if __name__ == "__main__":
    unittest.main()
