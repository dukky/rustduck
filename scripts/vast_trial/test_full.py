#!/usr/bin/env python3
"""Offline tests of full.py: a pretend Vast, a pretend machine and a pretend run. Rents nothing, needs no key.

  python3 scripts/vast_trial/test_full.py
"""
import contextlib
import hashlib
import importlib.util
import io
import json
import runpy
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import full  # noqa: E402
import test_trial  # noqa: E402
import trial as T  # noqa: E402

BIG = test_trial.OFFER | {"gpu_ram": 24564, "duration": 1e7, "inet_down": 2000}
NET = b"the net"


class Shell:
    """A machine whose run ends after `minutes`; files appear at home when they are pulled."""
    pubkey = "ssh-ed25519 AAAA full"

    def __init__(self, case, minutes=60, code=0, fail=None, raises=None, damaged=0, reboots=0, pin="a" * 64 + "  pin.json"):
        self.c, self.minutes, self.code, self.fail, self.raises, self.damaged, self.reboots, self.pin = case, minutes, code, fail, raises, damaged, reboots, pin
        self.at, self.begun, self.starts, self.pulls, self.kills, self.secrets, self.steps = None, None, 0, 0, 0, [], []

    def connect(self, inst):
        self.at = ("h", 1)
        return True

    def put(self, folder, names, timeout):
        return self.fail != "put"

    def secret(self, text, path):
        self.secrets.append(path)
        return self.fail != "secret"

    def ended(self):
        return self.begun is not None and T.now() - self.begun > self.minutes * 60

    def run(self, command, timeout=60):
        if self.raises and self.raises in command:
            self.raises = None
            raise T.Interrupted("signal 15")
        if "armed" in command:
            return 0, f"{int(T.now())}\n{int(T.now())}\n"
        if "remote.sh start" in command:
            self.steps.append(command.split("start ")[1].split()[0])
        if command.startswith("cat /root/trial/out/"):
            name, ext = command.rsplit("/", 1)[1].rsplit(".", 1)
            return 0, {"rc": "1" if name == self.fail else "0", "log": self.pin if name == "pin" else "", "time": "", "gpu": "", "load": ""}[ext]
        if "echo runs" in command:
            if self.reboots and T.now() - self.begun > 600:
                self.reboots -= 1
                return 0, "gone\n"
            return 0, "ended\n" if self.ended() else "runs\n"
        if "pkill" in command:
            self.kills += 1
            return 0, ""
        if "nohup setsid" in command:
            if self.fail == "start":
                return 1, "no"
            self.starts += 1
            self.begun = T.now()
        return 0, ""

    def pull(self, folder, out, have):
        self.pulls += 1
        if self.damaged:
            self.damaged -= 1
            raise OSError("arrived damaged")
        (out / "main.safe.ckpt").write_bytes(b"c")
        (out / "summary.log").write_text("cont: start --resume x\n")
        if not self.ended():
            return None
        if self.code == 0:
            (out / "qat.e2.bin").write_bytes(self.c.net)
            (out / "qat.e2.wts").write_bytes(b"w")
            (out / "done.json").write_text(json.dumps({"net": "/root/kb64a/run/full/qat.e2.bin", "sha256": hashlib.sha256(NET).hexdigest()}))
        (out / "ended").write_text(str(self.code))
        return self.code


class Case(test_trial.Case):
    # The parent's tests are not run again here (see load_tests); its pretend Vast is.
    def setUp(self):
        super().setUp()
        self.net = NET
        self.home = self.dir / "home"
        self.vast.offers = [dict(BIG)]
        self.keep = T.STATE, T.Api
        T.STATE = self.dir / "state"
        self.ledger = T.Ledger(self.dir / "l.json", 90, 90)
        self.folders = 0
        for n in ("skip", "h16", "both"):
            (self.dir / f"{n}-m1").mkdir(exist_ok=True)
            (self.dir / f"{n}-m1/net.bin").write_text(n)
            sha = hashlib.sha256(n.encode()).hexdigest()
            (self.dir / f"{n}-m1/done.json").write_text(json.dumps({"sha256": sha, "val_g13_quantized": "0.0199"}))
            full.launcher.SHAPES[n] = {k: v for k, v in full.launcher.SHAPES[n].items() if k not in ("sha256", "start")} | {"init": self.dir / f"{n}-m1/net.bin"}

    def tearDown(self):
        T.STATE, T.Api = self.keep
        super().tearDown()

    def go(self, lim=full.FULL, minutes=600, ledger=None, **kw):
        self.shell = Shell(self, **kw)
        return full.use(self.api, BIG, "RTX 4090", minutes, lim, ledger or self.ledger, self.folder(), self.dir, "R2=secret-read\n", self.home,
                        make_shell=lambda f: self.shell, watchdog=self.dog)

    def folder(self):
        self.folders += 1
        return self.dir / f"f{self.folders - 1}"

    def spent(self):
        return sum(self.ledger.rows.values())

    def test_whole_run(self):
        r = self.go()
        self.assertEqual((r["result"], r["destroyed"], self.vast.machines, self.dogs[0].ended), (0, True, {}, True))
        self.assertEqual(self.shell.steps, ["build", "download", "pin"])
        self.assertEqual((self.shell.starts, self.shell.kills), (1, 0))
        self.assertTrue(2 <= self.shell.pulls <= 4, self.shell.pulls)        # every 30 minutes and at the end
        order = next(b for m, p, b in self.vast.log if m == "PUT" and "/asks/" in p)
        self.assertEqual((order["disk"], order["label"].startswith("gpu-full-")), (200, True))
        self.assertAlmostEqual(self.at, 1_800_000_000 + 600 * 60 + 60)      # the watchdog's time
        self.assertIn(str(1_800_000_000 + 600 * 60), order["onstart"])      # the machine's own timer
        everything = json.dumps(self.vast.log) + "".join(p.read_text() for p in self.dir.glob("f0/*.json"))
        self.assertNotIn("secret-read", everything)
        self.assertAlmostEqual(self.spent(), T.hourly(BIG, full.FULL) * (self.t - 1_800_000_000) / 3600 + T.traffic(BIG, full.FULL), 1)

    def test_failure_before_training_destroys_at_once(self):
        for fail in ("put", "build", "download", "pin", "secret", "start"):
            with self.subTest(fail):
                t = self.t
                r = self.go(fail=fail)
                self.assertEqual((r["trained"], r["destroyed"], self.vast.machines), (False, True, {}))
                self.assertLess(self.t - t, 600)
        self.assertFalse(self.go(pin="nothing")["trained"])

    def test_signal_in_the_setup_destroys(self):
        for at in ("tar xf src.tar", "start build"):
            with self.subTest(at), self.assertRaises(T.Interrupted):
                self.go(raises=at)
            self.assertEqual(self.vast.machines, {})

    def test_never_destroyed_before_the_net_is_home(self):
        self.net = b"another net"       # what arrives is not what done.json says
        seen = []
        old = self.tick

        def tick(s):
            old(s)
            seen.append((T.now(), len(self.vast.machines)))
            if T.now() > 1_800_000_000 + 3 * 3600:
                self.net = NET
        T.sleep = tick
        r = self.go()
        self.assertEqual(r["result"], 0)
        self.assertTrue(all(n == 1 for t, n in seen if 1_800_000_000 + 600 < t < 1_800_000_000 + 3 * 3600))
        self.assertGreater(self.t, 1_800_000_000 + 3 * 3600)

    def test_deadline_destroys_whatever_is_missing(self):
        for kw in ({"minutes": 1e6}, {"damaged": 10 ** 9}):
            with self.subTest(kw):
                t = self.t
                r = full_run(self, 120, **kw)
                self.assertEqual((r["result"], r["destroyed"], self.vast.machines), ("deadline", True, {}))
                self.assertLess(self.t - t, 120 * 60)       # before the machine's timer and the watchdog
                self.assertGreater(self.t - t, 100 * 60)

    def test_damaged_copies_and_reboots(self):
        r = self.go(damaged=3)
        self.assertEqual((r["result"], r["destroyed"]), (0, True))
        r = self.go(reboots=2)
        self.assertEqual((r["result"], self.shell.starts), (0, 3))
        r = self.go(reboots=99)
        self.assertEqual((r["result"], r["destroyed"], self.vast.machines), ("the launcher keeps dying", True, {}))

    def test_stop_rule_and_crash_are_copied_home_then_destroyed(self):
        for code in (3, 1):
            r = self.go(code=code)
            self.assertEqual((r["result"], r["destroyed"], self.vast.machines), (code, True, {}))
            self.assertEqual((self.home / "ended").read_text(), str(code))

    def test_stopped_script_leaves_it_training_and_attach_goes_on(self):
        with self.assertRaises(full.Left):
            self.go(raises="echo runs")
        self.assertEqual((len(self.vast.machines), self.dogs[0].ended), (1, False))      # trains; the watchdog stays
        self.assertAlmostEqual(self.spent(), T.worst(BIG, 600, full.FULL), 3)              # the worst case stays booked
        top = T.STATE / "results-full/x"
        top.mkdir(parents=True)
        (self.dir / "f0").rename(top / "0")
        key = self.key()
        with contextlib.redirect_stdout(io.StringIO()):
            rc = full.attach(type("A", (), {"key_file": key}), make_shell=lambda f: self.shell, watchdog=self.dog)
            self.assertEqual((rc, self.vast.machines, len(self.dogs)), (0, {}, 2))
            with self.assertRaises(T.Stop):
                full.attach(type("A", (), {"key_file": key}), make_shell=lambda f: self.shell, watchdog=self.dog)
        self.assertGreater(json.loads((T.STATE / "ledger-full.json").read_text()).popitem()[1], 0)

    def test_attach_after_a_stop_in_the_setup_destroys(self):
        self.vast.machines[7] = {"id": 7, "label": "gpu-full-1-4090", "actual_status": "running"}
        p = T.STATE / "results-full/x/0"
        p.mkdir(parents=True)
        full.save(p, phase="setup", label="gpu-full-1-4090", start=self.t, deadline=self.t + 9999, price=0.4, traffic=1, small=False, home=str(self.home))
        self.assertEqual(full.attach(type("A", (), {"key_file": self.key()}), make_shell=lambda f: Shell(self), watchdog=self.dog), 1)
        self.assertEqual(self.vast.machines, {})

    def test_not_confirmed_destroyed_is_loud_and_stays_booked(self):
        self.vast.faults["destroy fails"] = 10000
        r = self.go()
        self.assertFalse(r["destroyed"])
        self.assertFalse(self.dogs[0].ended)
        self.assertAlmostEqual(self.spent(), T.worst(BIG, 600, full.FULL), 3)
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(full.verdict(r, self.home, False), 3)

    def test_machine_vanishes(self):
        shell_run = Shell.run

        def run(s, command, timeout=60):
            if "echo runs" in command:
                self.vast.machines.clear()
            return shell_run(s, command, timeout)
        Shell.run = run
        try:
            r = self.go()
        finally:
            Shell.run = shell_run
        self.assertEqual((r["result"], r["destroyed"]), ("the machine is gone", True))

    def test_lost_answer_to_the_order(self):
        self.vast.faults["lost answer"] = 1
        self.assertEqual(self.go()["result"], 0)
        self.assertEqual(sum(m == "PUT" and "/asks/" in p for m, p, _ in self.vast.log), 1)

    def test_too_slow_ends_early(self):
        lines = "".join(f"progress 9.0% {i}00M/68333M pos, RATEM pos/s (last 60 s), 9.99M pos/s overall, ETA 1:00 UTC (5 min), train 0.017\n" for i in range(5))
        run = Shell.run
        for rate, want in (("2.00", "too slow"), ("5.50", "")):
            Shell.run = lambda s, c, timeout=60: (0, lines.replace("RATE", rate)) if "^progress" in c else run(s, c, timeout)
            try:
                t = self.t
                r = full_run(self, 480, minutes=300)
            finally:
                Shell.run = run
            if want:
                self.assertIn(want, r["result"])
                self.assertEqual((r["trained"], r["destroyed"], self.vast.machines), (False, True, {}))
                self.assertLess(self.t - t, 3600)
            else:
                self.assertEqual(r["result"], 0)

    def test_copies_stay_within_the_booked_traffic(self):
        pull = Shell.pull

        def big(s, folder, out, have):      # every copy moves 1.2 GB and the last ones always fail
            full.kb64a_pull.moved += 1_200_000_000
            if s.ended():
                raise OSError("arrived damaged")
            return pull(s, folder, out, have)
        Shell.pull = big
        try:
            r = full_run(self, 1200, minutes=900)
        finally:
            Shell.pull = pull
        self.assertEqual((r["result"], r["destroyed"]), ("deadline", True))
        sent = json.loads((self.dir / "f0/state.json").read_text())["sent"]
        self.assertTrue(20e9 < sent < 26.3e9, sent)

    def test_dearer_than_offered(self):
        inst = T.Api.instance
        T.Api.instance = lambda s, i: (lambda x: x and x | {"dph_total": 0.9})(inst(s, i))
        try:
            r = self.go()
        finally:
            T.Api.instance = inst
        self.assertIn("an hour", r["result"])
        self.assertEqual((r["trained"], self.vast.machines), (False, {}))

    def test_rehearsal_command(self):
        """Its epochs stay whole and only the shuffle buffer shrinks (the two numbers are equal)."""
        spec = importlib.util.spec_from_file_location("kb64a_full_run", full.HERE.parent / "kb64a_full_run.py")
        q = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(q)
        (self.dir / "sources.list").write_text("a\nb\nc\n")
        for x in "abc":
            (self.dir / x).write_text(x)
        q.MACHINES["rented"]["manifest"] = self.dir / "sources.list"
        q.main = lambda: 0
        old = sys.modules.get("kb64a_full_run")
        sys.modules["kb64a_full_run"] = q
        try:
            with self.assertRaises(SystemExit):
                runpy.run_path(str(full.HERE.parent / "kb64a_rehearsal.py"))
        finally:
            sys.modules["kb64a_full_run"] = old
        c = q.command({"inputs": {"gpu": {"path": "g"}, "val-g13": {"path": "v"}}, "sources": []}, "main", [], "o")
        self.assertEqual((c[c.index("--epoch-size") + 1], c[c.index("--shuffle-buffer") + 1]), (str(q.SUB), "1048576"))
        self.assertGreater(q.SUB, 1 << 25)

    # -------- the split run

    def job(self, **kw):
        return {"shape": "skip", "last": None, "threads": [4, 8], "download": 4000} | kw

    def part(self, minutes=300, job=None, bid=True, lim=None, **kw):
        lim = lim or full.SPLIT[bid]
        o = T.at_bid(BIG | {"min_bid": 0.2, "inet_down_cost": 0.003, "inet_up_cost": 0.003}, 0.3, lim) if bid else BIG
        self.shell = Shell(self, **kw)
        return full.use(self.api, o, "RTX 4090", minutes, lim, self.ledger, self.folder(), self.dir, "k", self.home,
                        make_shell=lambda f: self.shell, watchdog=self.dog, job=job or self.job())

    def told(self):
        return json.loads((self.home / "rental-over.json").read_text())

    def test_split_bids_and_runs_to_the_deadline(self):
        t = self.t
        r = full.use(
            self.api, T.at_bid(BIG | {"min_bid": 0.2}, 0.3, full.SPLIT[True]), "RTX 4090", 300, full.SPLIT[True], self.ledger, self.folder(), self.dir, "k", self.home,
            make_shell=lambda f: setattr(self, "shell", Shell(self, minutes=1e6)) or self.shell, watchdog=self.dog, job=self.job())
        self.assertEqual((r["result"], r["destroyed"], self.vast.machines, self.dogs[0].ended), ("deadline", True, {}, True))
        order = next(b for m, p, b in self.vast.log if m == "PUT" and "/asks/" in p)
        self.assertEqual((order["price"], order["disk"], order["label"].startswith("gpu-full-split-")), (0.3, 170, True))
        self.assertTrue(285 * 60 < self.t - t < 300 * 60, (self.t - t) / 60)      # the last copy, then gone before the other timers
        self.assertTrue(13 <= self.shell.pulls <= 15, self.shell.pulls)             # every 20 minutes
        self.assertTrue(self.told()["destroyed"])

    def test_on_demand_order_has_no_price(self):
        self.part(bid=False)
        self.assertNotIn("price", next(b for m, p, b in self.vast.log if m == "PUT" and "/asks/" in p))

    def test_short_pause_is_waited_for(self):
        old, t = self.tick, self.t

        def tick(s):
            old(s)
            for m in self.vast.machines.values():
                m["actual_status"] = "exited" if 2000 < self.t - t < 3000 else "running"
        T.sleep = tick
        put, self.vast.answer = self.vast.answer, lambda *a: (200, {"success": True}) if a[0] == "PUT" and "/asks/" not in a[1] else put(*a)
        self.assertEqual(self.part()["result"], 0)

    def test_long_pause(self):
        old, t = self.tick, self.t

        def tick(s):
            old(s)
            for m in self.vast.machines.values():
                m["actual_status"] = "exited" if self.t - t > 5000 else "running"
        T.sleep = tick
        put, self.vast.answer = self.vast.answer, lambda *a: (200, {"success": True}) if a[0] == "PUT" and "/asks/" not in a[1] else put(*a)
        r = full.use(self.api, T.at_bid(BIG | {"min_bid": 0.2}, 0.3, full.SPLIT[True]), "RTX 4090", 600, full.SPLIT[True], self.ledger, self.folder(), self.dir, "k",
                     self.home, make_shell=lambda f: Shell(self, minutes=1e6), watchdog=self.dog, job=self.job())
        self.assertEqual((r["result"], r["destroyed"], self.vast.machines), ("interrupted", True, {}))
        self.assertTrue(5000 + 1500 <= self.t - t <= 5000 + 1500 + 200, self.t - t)
        self.assertTrue((self.home / "main.safe.ckpt").exists())

    def test_machine_stopped_before_the_setup_is_asked_for_again(self):
        self.vast.faults["status"] = "exited"       # the pretend Vast starts it when asked
        r = self.part()
        self.assertEqual((r["result"], self.vast.machines), (0, {}))
        self.assertTrue([1 for m, p, b in self.vast.log if m == "PUT" and "/asks/" not in p and b == {"state": "running"}])

    def test_cut_copy_never_replaces_the_good_one(self):
        """The real copy function: cut in the middle, wrong checksum, no answer at all, a file that is replaced meanwhile."""
        there, home = self.dir / "there", self.dir / "good"
        there.mkdir()
        home.mkdir()
        (home / "main.safe.ckpt").write_bytes(b"good" * 1000)
        (there / "main.safe.ckpt").write_bytes(b"newer" * 1000)
        tools = self.dir / "sha256sum"
        tools.write_text(f"#!{sys.executable}\nimport hashlib, sys\nprint(hashlib.sha256(open(sys.argv[1], 'rb').read()).hexdigest(), sys.argv[1])\n")
        tools.chmod(0o755)
        path = f'export PATH={self.dir}:$PATH; '
        for name, ssh in (("cut", ["bash", "-c", path + 'case "$0" in cat*) eval "$0" | head -c 700;; *) eval "$0";; esac']),
                          ("changed", ["bash", "-c", path + 'case "$0" in cat*) eval "$0" | tr n m;; *) eval "$0";; esac']),
                          ("silent", ["bash", "-c", "exit 0"]), ("lost", ["bash", "-c", "exit 255"])):
            with self.subTest(name):
                with self.assertRaises(Exception):
                    full.kb64a_pull.fetch(ssh, str(there), "main.safe.ckpt", home)
                self.assertEqual((home / "main.safe.ckpt").read_bytes(), b"good" * 1000)
        full.kb64a_pull.fetch(["bash", "-c", path + 'eval "$0"'], str(there), "main.safe.ckpt", home)
        self.assertEqual((home / "main.safe.ckpt").read_bytes(), b"newer" * 1000)

    def test_unreachable_machine_does_not_cost_money_for_hours(self):
        t, run = self.t, Shell.run
        Shell.run = lambda s, c, timeout=60: (255, "") if "echo runs" in c and self.t - t > 5000 else run(s, c, timeout)
        try:
            r = self.part(minutes=600)
        finally:
            Shell.run = run
        self.assertIn(r["result"], (0, "interrupted"))
        self.assertLess(self.t - t, 7000)

    def test_last_stage_must_be_home(self):
        pull = Shell.pull

        def main_only(s, folder, out, have):
            code = pull(s, folder, out, have)
            if code == 0:
                (out / "done.json").unlink()
                (out / "main.e32.bin").write_bytes(NET)
                (out / "main.json").write_text(json.dumps({"net": "/root/kb64a/run/full/main.e32.bin", "sha256": hashlib.sha256(self.want).hexdigest()}))
            return code
        Shell.pull = main_only
        try:
            self.want = NET
            self.assertEqual(self.part(job=self.job(last="main"))["result"], 0)
            self.want = b"other"
            self.assertEqual(self.part(minutes=200, job=self.job(last="main"))["result"], "deadline")
        finally:
            Shell.pull = pull

    def test_plan_stays_within_the_money(self):
        lim = full.SPLIT[True]
        self.vast.offers = [BIG | {"id": 1, "min_bid": 0.25, "inet_down_cost": 0.004}, BIG | {"id": 2, "min_bid": 0.05, "inet_down_cost": 0.004}, BIG | {"id": 3, "min_bid": 0.02, "inet_down_cost": 0.0185}]
        for stages in (1, 3):
            for dollars in (0.6, 1.3, 2.6):
                for done in (0, 50e9):
                    rows = full.split_plan(self.api, ["RTX 4090"], dollars, done, stages, lim)
                    for n, o, _, h, minutes in rows:
                        self.assertLessEqual(T.worst(o, minutes, lim), dollars)
                        self.assertLessEqual(n, sum(full.POSITIONS[:stages]) - done + 1)
                        self.assertGreaterEqual(o["bid"], 1.1 * o["min_bid"])
        rows = full.split_plan(self.api, ["RTX 4090"], 2.6, 0, 3, lim)
        self.assertEqual(rows[0][1]["id"], 2)
        self.assertEqual(rows[0][1]["bid"], 0.1)            # cheap: twice the minimum
        self.assertEqual(full.split_plan(self.api, ["RTX 4090"], 2.6, 0, 3, lim, 0.123)[0][1]["bid"], 0.123)

    def test_threads(self):
        self.assertEqual([full.threads({"cpu_cores_effective": c}) for c in (12, 16, 24, 64)], [[4, 8], [4, 8], [6, 12], [8, 16]])

    def rel(self, w=512):
        n = f"rel{w}"
        (self.dir / f"{n}.bin").write_text(n)
        keep = full.launcher.SHAPES[n]
        full.launcher.SHAPES[n] = keep | {"init": self.dir / f"{n}.bin", "sha256": hashlib.sha256(n.encode()).hexdigest()}
        self.addCleanup(lambda: full.launcher.SHAPES.update({n: keep}))
        self.addCleanup(lambda: full.launcher.use("desktop", "full"))
        return n

    def test_relations_stay_within_what_is_on_the_account(self):
        self.rel()
        self.vast.offers = [BIG | {"cpu_cores_effective": 32, "min_bid": 0.2, "inet_down_cost": 0.002, "inet_up_cost": 0.002}]
        self.assertEqual(full.REL_CAP, 5.60)
        rc, text = self.split_cli("--shape", "rel512", "--cap", "2.41")
        self.assertEqual((rc, "Dry run" in text), (0, True), text)
        self.assertIn("5.60 at most", self.split_cli("--shape", "rel512", "--cap", "5.61")[1])
        for more in (["--rehearse"], ["--stages", "main"], ["--arm"]):
            rc, text = self.split_cli("--shape", "rel512", "--cap", "2.41", *more)
            self.assertEqual((rc, "goes as far as the money" in text), (1, True), text)
        lim = full.SPLIT[True]
        full.launcher.use("desktop", "rel512")
        for n, o, _, h, minutes in full.split_plan(self.api, ["RTX 4090"], 2.35, 0, 3, lim):
            self.assertLessEqual(T.worst(o, minutes, lim), 2.35)
        full.launcher.use("desktop", "full")
        self.vast.offers[0]["cpu_cores_effective"] = 12       # too few to prepare the batches
        self.assertIn("No machine", self.split_cli("--shape", "rel512", "--cap", "2.41")[1])

    def pairs(self):
        n = "h1024pp"
        (self.dir / f"{n}.bin").write_text(n)
        keep = full.launcher.SHAPES[n]
        full.launcher.SHAPES[n] = keep | {"init": self.dir / f"{n}.bin", "sha256": hashlib.sha256(n.encode()).hexdigest(), "start": "0.02"}
        self.addCleanup(lambda: full.launcher.SHAPES.update({n: keep}))
        self.addCleanup(lambda: full.launcher.use("desktop", "full"))
        return n

    def test_pawn_pairs_have_their_own_money_and_two_stages(self):
        n = self.pairs()
        self.vast.offers = [BIG | {"cpu_cores_effective": 32, "min_bid": 0.2, "inet_down_cost": 0.002, "inet_up_cost": 0.002}]
        rc, text = self.split_cli("--shape", n, "--cap", "5.60", "--gpu", "RTX 4090")
        self.assertEqual((rc, "Dry run" in text), (0, True), text)
        self.assertIn("of 74.7 billion", text)
        self.assertIn("6.00 at most", self.split_cli("--shape", n, "--cap", "6.01")[1])
        self.assertEqual(full.rel_money(n)[0].name, "ledger-pairs.json")
        self.assertIn("add --on-demand", self.split_cli("--shape", n, "--cap", "5.50", "--gpu", "RTX 4090", "--rent")[1])
        self.assertEqual(self.vast.machines, {})
        self.assertIn("No machine", self.split_cli("--shape", n, "--cap", "5.50")[1])       # a 5090 unless named otherwise
        self.vast.offers[0]["machine_id"] = 35115
        self.assertIn("No machine", self.split_cli("--shape", n, "--cap", "5.50", "--gpu", "RTX 4090")[1])
        full.launcher.use("desktop", n)
        self.assertEqual([round(x / 1e9, 1) for x in full.positions()], [68.3, 0, 6.4])
        for gpu in ("RTX 5090", "RTX 5080", "RTX 5070 Ti"):
            trained, need = full.reach(BIG, gpu, 0, 0, 3)
            self.assertEqual(trained, 0)
            self.assertAlmostEqual(full.reach(BIG, gpu, need * 60, 0, 3)[0] / sum(full.positions()), 1, 6)

    def test_a_named_machine_that_is_offered_for_a_day(self):
        n = self.pairs()
        good = BIG | {"cpu_cores_effective": 32, "inet_down_cost": 0.002, "inet_up_cost": 0.002, "machine_id": 77}
        name = ["--shape", n, "--cap", "5.50", "--gpu", "RTX 4090", "--on-demand", "--machines", "1", "--machine", str(good["machine_id"])]
        for hours, more, want in ((28.7, [], False), (28.7, ["--lease-hours", "24"], True), (23.9, ["--lease-hours", "24"], False), (5, ["--lease-hours", "1"], False)):
            self.vast.offers = [good | {"duration": hours * 3600}]
            rc, text = self.split_cli(*name, *more)
            self.assertEqual("Dry run" in text, want, (hours, more, text))
        for bad in (name[:-2], [x for x in name if x != "--on-demand"], ["2" if name[i - 1] == "--machines" else x for i, x in enumerate(name)]):
            self.assertIn("one named machine", self.split_cli(*bad, "--lease-hours", "24")[1])

    def test_pawn_pairs_end_with_the_money_and_go_home(self):
        n = self.pairs()
        self.vast.offers = [BIG | {"cpu_cores_effective": 32, "min_bid": 0.2, "inet_down_cost": 0.002, "inet_up_cost": 0.002}]
        seen, full.launcher.checkpoint_seen, pulls = full.launcher.checkpoint_seen, lambda p, s: 30_000_000_000, Shell.pull

        def pull(s, folder, out, have):
            s.pulls += 1
            (out / "main.safe.ckpt").write_bytes(b"c")
            return None
        Shell.pull = pull
        shell = Shell(self, minutes=1e6)
        try:
            rc, text = self.split_cli("--shape", n, "--cap", "2.00", "--gpu", "RTX 4090", "--on-demand", "--rent", "--machines", "1", shells=[shell])
        finally:
            full.launcher.checkpoint_seen, Shell.pull = seen, pulls
        self.assertEqual((rc, self.vast.machines), (0, {}), text)
        self.assertLessEqual(sum(json.loads((T.STATE / "ledger-pairs.json").read_text()).values()), 2.00)
        self.assertFalse((T.STATE / "ledger-rel.json").exists())
        self.assertGreater(shell.pulls, 2)
        self.assertTrue(json.loads((self.dir / f"kb64a-{n}/full/rental-over.json").read_text())["destroyed"])

    def test_relations_end_with_the_money_and_the_checkpoint_at_home(self):
        self.rel()
        self.vast.offers = [BIG | {"cpu_cores_effective": 32, "min_bid": 0.2, "inet_down_cost": 0.002, "inet_up_cost": 0.002}]
        seen, full.launcher.checkpoint_seen = full.launcher.checkpoint_seen, lambda p, s: 30_000_000_000
        pulls = Shell.pull

        def pull(s, folder, out, have):
            s.pulls += 1
            (out / "main.safe.ckpt").write_bytes(b"c")
            return None
        Shell.pull = pull
        shell = Shell(self, minutes=1e6)
        t = self.t
        try:
            rc, text = self.split_cli("--shape", "rel512", "--cap", "2.41", "--gpu", "RTX 4090", "--rent", "--machines", "1", shells=[shell])
        finally:
            full.launcher.checkpoint_seen, Shell.pull = seen, pulls
        self.assertEqual((rc, self.vast.machines), (0, {}), text)
        self.assertIn("30.0 of 108.9 billion", text)
        self.assertLessEqual(sum(json.loads((T.STATE / "ledger-rel.json").read_text()).values()), 2.41)
        self.assertFalse((T.STATE / "ledger-split.json").exists())
        self.assertGreater(shell.pulls, 3)
        self.assertGreater(self.t - t, 3600)
        self.assertTrue(json.loads((self.dir / "kb64a-rel512/full/rental-over.json").read_text())["destroyed"])

    def test_relations_are_forecast_slower_and_their_rows_must_be_home(self):
        self.rel(), self.rel(256)
        need = {}
        for n in ("rel256", "rel512"):
            full.launcher.use("desktop", n)
            need[n] = full.reach(BIG, "RTX 5090", 0, 0, 3)[1]
        full.launcher.use("desktop", "full")
        self.assertTrue(full.reach(BIG, "RTX 5090", 0, 0, 3)[1] < need["rel256"] < need["rel512"], need)
        m = full.Machine(None, None, 1, 0, self.dir, {}, home=self.dir)
        m.job = self.job(shape="rel512", last="main")
        for name in ("summary.log", "ended"):
            (self.dir / name).write_text("0")
        (self.dir / "main.e32.bin").write_bytes(b"n")
        (self.dir / "main.e32.bin.rel").write_bytes(b"r")
        done = {"net": "/x/main.e32.bin", "sha256": hashlib.sha256(b"n").hexdigest()}
        for more, bad in (({}, ["main.e32.bin.rel"]), ({"rel_sha256": hashlib.sha256(b"r").hexdigest()}, []), ({"rel_sha256": "x"}, ["main.e32.bin.rel"])):
            (self.dir / "main.json").write_text(json.dumps(done | more))
            self.assertEqual(m.missing(0), bad)

    def split_cli(self, *a, shells=()):
        """The whole command with a pretend R2, payload and machines; returns (code, text)."""
        shells = list(shells)
        keep = full.make_payload, full.stored_data, full.r2.read_env, full.launcher.AGENTS, full.T.KEY
        full.make_payload = lambda folder, split=False: (folder / "kb64a").mkdir(parents=True, exist_ok=True) or "c0"
        full.stored_data, full.r2.read_env, full.launcher.AGENTS = lambda s: None, lambda *x: (("a", "b", "c"), None), self.dir
        real = full.split
        full.split = lambda a: real(a, make_shell=lambda f: shells.pop(0), watchdog=self.dog)
        try:
            return self.cli("split", *(() if "--shape" in a else ("--shape", "skip")), *a)
        finally:
            full.make_payload, full.stored_data, full.r2.read_env, full.launcher.AGENTS, full.T.KEY = keep
            full.split = real

    def test_shape_named_during_the_download(self):
        self.addCleanup(setattr, full.launcher, "checkpoint_seen", full.launcher.checkpoint_seen)
        full.launcher.checkpoint_seen = lambda p, s: 20_000_000_000
        self.vast.offers = [BIG | {"id": 1, "machine_id": 1, "min_bid": 0.2, "inet_down_cost": 0.002, "inet_up_cost": 0.002}]
        for name in ("both", None):
            shell, t, old = Shell(self, minutes=1e6), self.t, self.tick

            def tick(s):
                old(s)
                if name and self.t - t > 1000 and not (T.STATE / "split-shape").exists():
                    self.assertEqual(self.vast.machines and "choose" not in shell.steps, True)
                    self.assertEqual(full.main(["shape", name]), 0)
            T.sleep = tick
            rc, text = self.split_cli("--shape", "later", "--cap", "1.3", "--gpu", "RTX 4090", "--rent", "--machines", "1", shells=[shell])
            T.sleep = old
            self.assertEqual(self.vast.machines, {})
            if name:
                self.assertEqual((rc, shell.steps), (0, ["build", "download", "choose", "pin"]), text)
                self.assertTrue(json.loads((self.dir / "kb64a-both/full/rental-over.json").read_text())["destroyed"])
                self.assertIn("not empty", self.split_cli("--shape", "later", "--cap", "1.3")[1])
                (self.dir / "kb64a-both").rename(self.dir / "moved")
                (T.STATE / "ledger-split.json").unlink()
                (T.STATE / "results-full").rename(self.dir / "results-1")      # the pretend runs take no real time, the folder's name is a second
            else:
                self.assertEqual((rc, shell.steps), (1, ["build", "download"]), text)
                self.assertIn("nobody named a shape", text)
                self.assertLess(self.t - t, 3600)

    def test_small_net_first_then_another_shape_without_renting_again(self):
        self.vast.offers = [BIG | {"id": 1, "machine_id": 1, "min_bid": 0.2, "inet_down_cost": 0.002, "inet_up_cost": 0.002}]
        self.addCleanup(setattr, full.launcher, "checkpoint_seen", full.launcher.checkpoint_seen)
        full.launcher.checkpoint_seen = lambda p, s: 20_000_000_000
        self.addCleanup(setattr, full.kb64a_pull, "fetch", full.kb64a_pull.fetch)
        full.kb64a_pull.fetch = lambda ssh, folder, name, out: (out / name).write_bytes(b"small")
        full.launcher.SHAPES["both"]["bytes"], keep = 5, full.launcher.SHAPES["both"]["bytes"]
        self.addCleanup(lambda: full.launcher.SHAPES["both"].update(bytes=keep))
        for fail in (None, "arm"):
            shell, t, old = Shell(self, minutes=1e6, fail=fail), self.t, self.tick
            shell.cmd = lambda at, c: ["ssh", c]
            real, sent = shell.run, []
            shell.run = lambda c, timeout=60, real=real, sent=sent: (sent.append(c), real(c, timeout))[1]

            def tick(s):
                old(s)
                if self.vast.machines and self.t - t > 5000 and not (T.STATE / "split-shape").exists():
                    full.main(["shape", "h16"])
            T.sleep = tick
            rc, text = self.split_cli("--arm", "--cap", "1.3", "--gpu", "RTX 4090", "--rent", "--machines", "1", shells=[shell])
            T.sleep = old
            self.assertEqual((rc, shell.steps), (0, ["build", "download", "arm", "choose", "pin", "choose", "pin"]), text)
            small = self.dir / "kb64a-split/arm-both-s1/net.bin"
            self.assertEqual(small.exists(), not fail)
            small.unlink(missing_ok=True)
            self.assertEqual((shell.starts, len([m for m, p, _ in self.vast.log if m == "PUT" and "/asks/" in p])), (2, 2 if fail else 1))
            self.assertEqual(sum("run/old-" in c for c in sent), 1)
            for n in ("skip", "h16"):       # both can be taken over
                self.assertTrue(json.loads((self.dir / f"kb64a-{n}/full/rental-over.json").read_text())["destroyed"])
                self.assertTrue((self.dir / f"kb64a-{n}/full/main.safe.ckpt").exists())
                (self.dir / f"kb64a-{n}").rename(self.dir / f"moved-{n}-{fail}")
            self.assertIn("kb64a-h16", text)
            self.assertEqual(self.vast.machines, {})
            (T.STATE / "ledger-split.json").unlink()
            (T.STATE / "results-full").rename(self.dir / f"results-{fail}")

    def test_warm_start_that_is_still_in_training(self):
        self.vast.offers = [BIG | {"id": 1, "machine_id": 1, "min_bid": 0.2, "inet_down_cost": 0.002, "inet_up_cost": 0.002}]
        self.addCleanup(setattr, full.launcher, "checkpoint_seen", full.launcher.checkpoint_seen)
        full.launcher.checkpoint_seen = lambda p, s: 20_000_000_000
        made = self.dir / "both-m1/done.json"
        text0 = made.read_text()
        for comes in (True, False):
            made.unlink(missing_ok=True)
            rc, text = self.split_cli("--shape", "both", "--cap", "1.3")
            self.assertEqual((rc, "Dry run" in text, "not there yet" in text), (0, True, True), text)
            shell, t, old = Shell(self, minutes=1e6), self.t, self.tick

            def tick(s):
                old(s)
                if comes and self.vast.machines and self.t - t > 1000 and not made.exists():
                    self.assertEqual(shell.steps, ["build", "download"])
                    made.write_text(text0)
            T.sleep = tick
            rc, text = self.split_cli("--shape", "both", "--cap", "1.3", "--gpu", "RTX 4090", "--rent", "--machines", "1", shells=[shell])
            T.sleep = old
            self.assertEqual(self.vast.machines, {})
            self.assertEqual((rc, shell.steps), (0, ["build", "download", "choose", "pin"]) if comes else (1, ["build", "download"]), text)
            if comes:
                self.assertTrue((self.dir / "kb64a-both/full/main.safe.ckpt").exists())
                (self.dir / "kb64a-both").rename(self.dir / "moved")
                (T.STATE / "ledger-split.json").unlink()
                (T.STATE / "results-full").rename(self.dir / "results-1")
            else:
                self.assertIn("warm start is not ready", text)

    def test_refused_order_is_repeated_and_costs_nothing(self):
        self.vast.offers = [BIG | {"id": 1, "machine_id": 1, "min_bid": 0.2, "inet_down_cost": 0.002, "inet_up_cost": 0.002}]
        self.addCleanup(setattr, full.launcher, "checkpoint_seen", full.launcher.checkpoint_seen)
        full.launcher.checkpoint_seen = lambda p, s: 20_000_000_000
        a = ("--cap", "1.3", "--gpu", "RTX 4090", "--rent", "--machines", "1", "--machine", "1")
        self.vast.faults["taken"] = 3
        rc, text = self.split_cli(*a, shells=[Shell(self, minutes=1e6) for _ in range(4)])
        self.assertEqual((rc, len([m for m, p, _ in self.vast.log if m == "PUT" and "/asks/" in p])), (0, 4), text)
        self.assertEqual(sorted(json.loads((T.STATE / "ledger-split.json").read_text()).values())[:-1], [0, 0, 0])
        self.assertTrue(all(d.ended for d in self.dogs))
        self.assertEqual(self.vast.machines, {})
        (self.dir / "kb64a-skip").rename(self.dir / "moved")
        (T.STATE / "results-full").rename(self.dir / "results-1")
        (T.STATE / "ledger-split.json").unlink()
        orders = [b for m, p, b in self.vast.log if m == "PUT" and "/asks/" in p]
        self.assertTrue(all(b["cancel_unavail"] for b in orders))
        n = len(orders)
        self.vast.faults["status"], t = "created", self.t       # accepted, but it never starts
        rc, text = self.split_cli(*a, "--queue", shells=[Shell(self)])
        orders = [b for m, p, b in self.vast.log if m == "PUT" and "/asks/" in p][n:]
        self.assertEqual((rc, len(orders), "cancel_unavail" in orders[0], self.vast.machines), (1, 1, False, {}), text)
        self.assertLess(self.t - t, 1100)
        del self.vast.faults["status"]
        (T.STATE / "results-full").rename(self.dir / "results-2")
        (T.STATE / "ledger-split.json").unlink()
        self.vast.faults["taken"] = 1000
        t = self.t
        rc, text = self.split_cli(*a, shells=[Shell(self) for _ in range(40)])
        self.assertEqual((rc, self.vast.machines), (1, {}), text)
        self.assertLess(self.t - t, 1200)
        self.assertEqual(sum(json.loads((T.STATE / "ledger-split.json").read_text()).values()), 0)

    def extended(self, timer, cap=3.70, pause=(), bid=None):
        """A training machine whose script was stopped, then `extend --go`. `timer(n)`: the answer to the n-th try to move the timer on it."""
        t = self.t
        with self.assertRaises(full.Left):
            self.part(minutes=300, raises="echo runs")
        old = self.shell
        old.minutes = 1e6
        top = T.STATE / "results-full/x"
        top.mkdir(parents=True)
        (self.dir / f"f{self.folders - 1}").rename(top / "0")
        state = top / "0/state.json"
        row = json.loads(state.read_text())
        (T.STATE / "ledger-split.json").write_text(json.dumps(self.ledger.rows))
        real, tries, killed, gone = old.run, [], [], []

        def run(c, timeout=60):
            if "guard-" in c:
                tries.append(self.t)
                return timer(len(tries))
            if "echo runs" in c and pause and self.t - t > pause[1] and not gone:       # back after the pause, without the launcher
                gone.append(self.t)
                return 0, "gone\n"
            return real(c, timeout)
        old.run = run
        tick = self.tick

        def paused(s):
            tick(s)
            for m in self.vast.machines.values():
                m["actual_status"] = "exited" if pause and pause[0] < self.t - t < pause[1] else "running"
        T.sleep = paused
        a = type("A", (), {"key_file": self.key(), "cap": cap, "hours": None, "go": False, "bid": bid})
        kw = dict(make_shell=lambda f: old, watchdog=self.dog, old_dogs=lambda l: [4242], kill=lambda i, s: killed.append(i))
        put = self.vast.answer
        self.bids = []

        def answer(m, p, body, auth):
            if p.startswith("/v0/users/current"):
                return 200, {"credit": 5.5}
            if "bid_price" in p:
                self.bids.append(body)
            return (200, {"success": True}) if m == "PUT" and "/asks/" not in p else put(m, p, body, auth)
        self.vast.answer = answer
        n = len(self.dogs)
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(full.extend(a, **kw), 0)
            self.assertEqual((json.loads(state.read_text()), tries, killed, len(self.dogs)), (row, [], [], n))     # a dry run
            for cap_, words in ((4.81, "at most"), (1.0, "no more time")):
                with self.assertRaisesRegex(T.Stop, words):
                    full.extend(type("A", (), vars(a) | {"cap": cap_, "go": True}), **kw)
            self.assertEqual((json.loads(state.read_text()), tries, killed, len(self.dogs)), (row, [], [], n))
            a.go = True
            full.extend(a, **kw)
        now = json.loads(state.read_text())
        self.assertEqual((killed, len(self.dogs), self.dogs[-1].ended, self.vast.machines, now["phase"]), ([4242], n + 1, True, {}, "ended"))
        self.assertLessEqual(now["deadline"] - t, (cap - now["traffic"]) / now["price"] * 3600 + 1)
        self.assertLessEqual(sum(json.loads((T.STATE / "ledger-split.json").read_text()).values()), cap)
        return row, now, tries

    def test_extend_moves_every_timer(self):
        row, now, tries = self.extended(lambda n: (0, "moved\nkept\n"))
        self.assertGreater(now["deadline"], row["deadline"] + 3600)
        self.assertTrue(row["deadline"] < self.t < now["deadline"])       # it trained past the old deadline and ended before the new one
        self.assertEqual((now["box"], len(tries)), (now["deadline"], 1))

    def test_extend_with_a_higher_bid(self):
        inst = T.Api.instance
        T.Api.instance = lambda s, i: (lambda x: x and x | {"dph_base": 0.3})(inst(s, i))
        self.addCleanup(setattr, T.Api, "instance", inst)
        row, now, tries = self.extended(lambda n: (0, "moved\nkept\n"), bid=0.4)
        bids = [b for m, p, b in self.vast.log if "bid_price" in p] or self.bids
        self.assertEqual([b["price"] for b in bids], [0.4])
        self.assertAlmostEqual(now["price"], row["price"] + 0.1)
        # the past at the old price, the rest at the new one
        at, end = tries[0], now["deadline"]
        self.assertAlmostEqual(now["price"] * (end - row["start"]) / 3600 + now["traffic"], row["price"] * (at - row["start"]) / 3600 + now["price"] * (end - at) / 3600 + row["traffic"], delta=0.02)

    def test_extend_with_a_timer_that_stays(self):
        row, now, tries = self.extended(lambda n: (5, ""))
        self.assertGreater(len(tries), 20)
        self.assertLess(self.t, row["deadline"])            # the last copy and the end come before the old timer
        self.assertGreater(self.t, row["deadline"] - 1800)

    def test_extend_with_a_timer_that_answers_late(self):
        row, now, tries = self.extended(lambda n: (0, "moved\nkept\n") if n > 3 else (255, ""))
        self.assertEqual((len(tries), self.t > row["deadline"]), (4, True))

    def test_extend_during_a_pause(self):
        row, now, tries = self.extended(lambda n: (0, "moved\nkept\n"), pause=(60, 1400))
        self.assertTrue(row["deadline"] < self.t < now["deadline"])
        self.assertGreaterEqual(tries[0], row["start"] + 1400)

    def test_pause_after_the_old_deadline(self):
        row, now, tries = self.extended(lambda n: (0, "moved\nkept\n"), cap=4.7, pause=(19000, 20000))
        self.assertGreater(self.t, row["deadline"] + 3600)
        self.assertEqual(len(tries), 2)                     # looked after again when the machine came back

    def test_timer_script(self):
        """The shell part, with a pretend timer: the new one runs before the old one ends, and a new one that cannot reach Vast changes nothing."""
        if not Path("/proc/self/environ").exists():
            self.skipTest("needs /proc")
        import os
        import time
        for ok in (True, False):
            box = self.dir / f"box{ok}"
            box.mkdir()
            text = T.onstart("k", 1000).split("<<'GUARD'\n")[1].split("GUARD\n")[0].replace("/root/trial", str(box))
            text = text.replace("sleep 5\n", "sleep 0.2\n").replace("until command -v curl", "until true")
            text = "\n".join('call() { [ "$1" = GET ] && ' + ('[ "$CONTAINER_API_KEY" = kk ] && echo 200' if ok else 'false') + '; echo $1 >> ' + f"{box}/calls; }}" if x.startswith("call()") else x for x in text.split("\n"))
            text = text.replace("-lt 1000 ]", f"-lt {int(time.time()) + 500} ]")
            (box / "guard.sh").write_text(text)
            old = subprocess.Popen(["bash", str(box / "guard.sh")], env={"PATH": os.environ["PATH"], "CONTAINER_API_KEY": "kk", "CONTAINER_ID": "1"}, start_new_session=True)
            time.sleep(1)
            new = int(time.time()) + 9000
            script = full.TIMER.replace("@NEW@", str(new)).replace("/root/trial", str(box)).replace("/root/onstart.sh", str(box / "onstart.sh")).replace("seq 40", "seq 4")
            (box / "onstart.sh").write_text(T.onstart("k", 1000))
            r = subprocess.run(["bash", "-c", script], env={"PATH": os.environ["PATH"]}, capture_output=True, text=True, timeout=60)
            alive = subprocess.run(["pgrep", "-f", f"^bash {box}/guard"], capture_output=True, text=True).stdout.split()
            args = [Path(f"/proc/{i}/cmdline").read_text() for i in alive]
            for i in alive:
                os.kill(int(i), 9)
            old.kill()
            old.wait()
            if ok:
                self.assertEqual((r.returncode, "moved" in r.stdout, [f"guard-{new}.sh" in x for x in args]), (0, True, [True]), r.stderr)
                self.assertIn("kept", r.stdout)
                self.assertEqual((box / "onstart.sh").read_text(), T.onstart("k", new))
            else:
                self.assertEqual((r.returncode, "moved" in r.stdout, ["guard.sh" in x for x in args]), (5, False, [True]), r.stderr)
            self.assertNotIn("DELETE", (box / "calls").read_text())

    def test_end_then_go_on_with_an_on_demand_machine(self):
        self.addCleanup(setattr, full.launcher, "checkpoint_seen", full.launcher.checkpoint_seen)
        full.launcher.checkpoint_seen = lambda p, s: int(p.read_bytes() or 0)
        self.addCleanup(setattr, full.launcher, "AGENTS", full.launcher.AGENTS)
        full.launcher.AGENTS = self.dir
        pull, seen = Shell.pull, [23_000_000_000]
        self.addCleanup(setattr, Shell, "pull", pull)

        def copy(s, folder, out, have):
            s.pulls += 1
            (out / "main.safe.ckpt").write_text(str(seen[0]))
            (out / "main.log1").write_text("x")
            (out / "pin.json").write_text('{"machine": "rented"}')
        Shell.pull = copy
        for paused in (False, True):
            self.home = self.dir / "kb64a-skip/full"
            n = self.folders
            with self.assertRaises(full.Left):
                self.part(minutes=300, raises="echo runs")
            top = T.STATE / f"results-full/x{paused}"
            top.mkdir(parents=True)
            (self.dir / f"f{n}").rename(top / "0")
            copy(self.shell, None, self.home, None)
            pulls, killed = self.shell.pulls, []
            (T.STATE / "ledger-split.json").write_text(json.dumps(self.ledger.rows))
            seen[0] += 4_000_000_000
            for m in self.vast.machines.values():
                m["actual_status"] = "exited" if paused else "running"
            self.t += 3600
            shell = self.shell
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                rc = full.end(type("A", (), {"key_file": self.key()}), make_shell=lambda f: shell, old_dogs=lambda l: [77], kill=lambda i, s: killed.append(i))
            self.assertEqual((rc, self.vast.machines, killed, shell.pulls - pulls), (0, {}, [77], 0 if paused else 1), out.getvalue())
            self.assertIn("23.0 billion" if paused and seen[0] == 27_000_000_000 else f"{(seen[0] - (4e9 if paused else 0)) / 1e9:.1f} billion", out.getvalue())
            self.assertLess(json.loads((T.STATE / "ledger-split.json").read_text()).popitem()[1], 1.2)     # what it cost, not the worst case
        self.vast.offers = [BIG | {"id": 9, "machine_id": 9, "inet_down_cost": 0.002, "inet_up_cost": 0.002}]
        n = len(self.vast.log)
        real = self.vast.answer
        self.vast.answer = lambda m, p, *x: (200, {"credit": 6.5}) if p.startswith("/v0/users/current") else real(m, p, *x)
        a = ("--on-demand", "--machine", "9", "--machines", "1", "--cap", "5.40", "--reserve", "0.5", "--gpu", "RTX 4090")
        self.assertIn("not empty", self.split_cli(*a)[1])
        shell = Shell(self, minutes=1e6)
        rc, text = self.split_cli(*a, "--go-on", "--rent", shells=[shell])
        self.assertEqual((rc, self.vast.machines), (0, {}), text)
        order = next(b for m, p, b in self.vast.log[n:] if m == "PUT" and "/asks/" in p)
        self.assertNotIn("price", order)
        sent = T.STATE / "split-payload/kb64a/run/full"
        self.assertEqual(sorted(x.name for x in sent.iterdir()), ["main.log1", "main.safe.ckpt"])
        self.assertLessEqual(sum(json.loads((T.STATE / "ledger-split.json").read_text()).values()), 5.40)

    def test_named_machine_and_credit(self):
        cheap = BIG | {"inet_down_cost": 0.002, "inet_up_cost": 0.002}
        self.vast.offers = [cheap | {"id": 1, "machine_id": 1, "min_bid": 0.1}, cheap | {"id": 2, "machine_id": 2, "min_bid": 0.25, "reliability": 0.918}]
        self.assertIn("Machine 2 is not offered", self.split_cli("--cap", "2.70", "--machine", "2")[1])      # 0.918 is under the floor
        rc, text = self.split_cli("--cap", "2.70", "--machine", "2", "--reliability", "0.9")
        self.assertEqual((rc, "  2 XX" in text, "  1 XX" in text), (0, True, False), text)
        self.assertFalse([b for m, p, b in self.vast.log if p == "/v0/bundles/" and b.get("type") == "bid" and "dph_total" in b])
        self.assertNotIn("  2 XX", self.split_cli("--cap", "2.70")[1])        # 0.918 only for the named one
        self.assertIn("No machine", self.split_cli("--cap", "2.70", "--bid", "0.05")[1])      # under every minimum: refused, not raised
        T.STATE.mkdir(parents=True, exist_ok=True)
        held = full.alone()
        self.assertIn("Dry run", self.split_cli("--cap", "2.70")[1])
        self.assertIn("being watched already", self.split_cli("--cap", "2.70", "--rent")[1])
        held.close()
        self.assertIn("Machine 3 is not offered", self.split_cli("--cap", "2.70", "--machine", "3")[1])
        real = self.vast.answer
        self.vast.answer = lambda m, p, *a: (200, {"credit": 1.0}) if p.startswith("/v0/users/current") else real(m, p, *a)
        self.assertIn("Usable now: $0.94", self.split_cli("--cap", "2.70")[1])

    def test_split_command(self):
        self.vast.offers = [BIG | {"id": n, "machine_id": n, "min_bid": 0.2 + n / 100, "inet_down_cost": 0.002, "inet_up_cost": 0.002} for n in (1, 2, 3)]
        rc, text = self.split_cli("--cap", "2.70")
        self.assertEqual((rc, "Dry run" in text), (0, True), text)
        self.assertEqual(self.split_cli("--cap", "5.61")[0], 1)
        self.assertIn("No machine", self.split_cli("--cap", "0.40")[1])
        self.assertFalse([x for x in self.vast.log if x[0] in ("PUT", "DELETE")])
        home = self.dir / "kb64a-skip/full"
        full.launcher.checkpoint_seen, old = lambda p, s: 20_000_000_000, full.launcher.checkpoint_seen
        pulls = Shell.pull

        def pull(s, folder, out, have):
            s.pulls += 1
            (out / "main.safe.ckpt").write_bytes(b"c")
            return None
        Shell.pull = pull
        lost = Shell(self, minutes=1e6)
        real_run = lost.run
        lost.run = lambda c, timeout=60: (self.vast.machines.clear(), (255, ""))[1] if "echo runs" in c and self.t - lost.begun > 7200 else real_run(c, timeout)
        second = Shell(self, minutes=1e6)
        try:
            rc, text = self.split_cli("--cap", "2.70", "--gpu", "RTX 4090", "--rent", shells=[lost, second])
        finally:
            full.launcher.checkpoint_seen, Shell.pull = old, pulls
        orders = [p for m, p, _ in self.vast.log if m == "PUT" and "/asks/" in p]
        self.assertEqual((rc, orders), (0, ["/v0/asks/1/", "/v0/asks/2/"]), text)
        self.assertTrue((T.STATE / "split-payload/kb64a/run/full/main.safe.ckpt").exists())       # the second machine got the checkpoint
        self.assertFalse((T.STATE / "split-payload/kb64a/run/full/rental-over.json").exists())
        self.assertEqual(self.vast.machines, {})
        self.assertLessEqual(sum(json.loads((T.STATE / "ledger-split.json").read_text()).values()), 2.70)
        self.assertIn("20.0 of 108.9 billion", text)
        self.assertIn("not empty", self.split_cli("--cap", "2.70")[1])
        (home / "pin.json").write_text('{"machine": "desktop"}')
        self.assertIn("taken", self.split_cli("--cap", "2.70", "--go-on")[1])

    # -------- money before renting

    def test_cap_holds(self):
        w = T.worst(BIG, 600, full.FULL)
        small = T.Ledger(self.dir / "m.json", w - 0.01, w - 0.01)
        with self.assertRaises(T.Stop):
            self.go(ledger=small)
        self.assertEqual((self.vast.log, self.dogs), ([], []))
        ok = T.Ledger(self.dir / "m.json", w + 0.01, w + 0.01)
        self.go(ledger=ok, fail="build")
        self.assertLess(ok.total(), 0.2)        # it never fetched the data
        with self.assertRaises(T.Stop):         # what the first machine cost counts
            self.go(ledger=ok)

    def test_worst_case_counts_disk_data_and_deadline(self):
        o = BIG | {"dph_total": 0.40, "dph_base": 0.38, "storage_cost": 0.365, "inet_down_cost": 0.02, "inet_up_cost": 0.02}
        self.assertAlmostEqual(T.hourly(o, full.FULL), 0.48)        # 200 GB at $0.365 a month
        self.assertAlmostEqual(T.worst(o, 600, full.FULL), 0.48 * 605 / 60 + 165 * 0.02)
        _, _, _, h, minutes = full.plan(self.api, ["RTX 4090"])[0]
        self.assertAlmostEqual(minutes, h * 75, delta=1)            # forecast plus 25%
        self.assertTrue(9 < h < 12, h)

    def test_traffic_price_counts_in_the_choice(self):
        self.vast.offers = [BIG | {"id": 1, "dph_total": 0.39, "inet_down_cost": 0.03}, BIG | {"id": 2, "dph_total": 0.42, "inet_down_cost": 0.0}]
        self.assertEqual([x[1]["id"] for x in full.plan(self.api, ["RTX 4090"])], [2, 1])

    def test_least_total_cost_first(self):
        """Not the least price per hour: the data and the time to fetch it count, and the list shows the total."""
        cheap = {"dph_total": 0.30, "dph_base": 0.2, "storage_cost": 0.1}
        self.vast.offers = [BIG | cheap | {"id": 1, "inet_down_cost": 0.012, "inet_up_cost": 0.012, "inet_down": 8000},
                            BIG | cheap | {"id": 2, "dph_total": 0.34, "inet_down_cost": 0.0013, "inet_up_cost": 0.0013, "inet_down": 8000},
                            BIG | cheap | {"id": 3, "dph_total": 0.34, "inet_down_cost": 0.0013, "inet_up_cost": 0.0013, "inet_down": 900}]
        rows = full.plan(self.api, ["RTX 4090"])
        self.assertEqual([x[1]["id"] for x in rows], [2, 3, 1])
        dollars, o, _, h, _ = rows[0]
        self.assertAlmostEqual(dollars, h * 0.34 + 165 * 0.0013)
        rc, text = self.cli("run", "--cap", "9", "--gpu", "RTX 4090")
        self.assertIn(f"${dollars:6.2f}", text.split("least total first")[1].splitlines()[1])

    def test_bad_offers(self):
        bad = [{"gpu_ram": 12000}, {"inet_down": 400}, {"inet_down_cost": 0.05}, {"reliability": 0.98}, {"duration": 90000}, {"dph_total": 0.7}, {"geolocation": "Sichuan, CN"},
               {"storage_cost": 2.0}, {"verification": "unverified"}, {"is_bid": True}]
        self.vast.offers = [BIG | b for b in bad]
        self.assertEqual(full.plan(self.api, ["RTX 4090"]), [])

    def test_rehearsal_fits_half_a_dollar(self):
        dearest = BIG | {"dph_total": 0.40, "dph_base": 0.1, "inet_down_cost": 0.01, "inet_up_cost": 0.01}
        self.assertLess(T.worst(dearest, full.REHEARSAL_MINUTES, full.SMALL), full.REHEARSAL_CAP)
        self.assertEqual(full.SMALL.traffic_price, 0.01)
        with self.assertRaises(T.Stop):
            full.ledger_for(True, 0.51)

    def test_rehearsal_kills_the_trainer_once(self):
        r = full_run(self, 40, lim=full.SMALL, ledger=T.Ledger(self.dir / "s.json", 0.5, 0.5), minutes=8)
        self.assertEqual((r["result"], self.shell.kills, self.vast.machines), (0, 1, {}))
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(full.verdict(r, self.home, True), 1)       # no second log: the retry was not seen
            (self.home / "main.log2").write_text("")
            self.assertEqual(full.verdict(r, self.home, True), 0)

    def key(self):
        key = self.dir / "key"
        key.write_text("secret-key\n")
        key.chmod(0o600)
        api = self.keep[1]
        T.Api = lambda k: api(k, self.vast.base)
        return key

    def cli(self, *a):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            try:
                rc = full.main([*a, "--key-file", str(self.key())])
            except SystemExit as e:
                rc = e.code
        return rc, out.getvalue() + err.getvalue()

    def test_command_line(self):
        self.assertEqual(self.cli("run")[0], 2)                         # no cap, no run
        self.assertIn("--cap", self.cli("rehearse", "--rent")[1])
        rc, text = self.cli("run", "--cap", "9")
        self.assertEqual(rc, 1)
        self.assertIn("credit", text)                                   # $5 of credit does not cover the worst case
        rc, text = self.cli("run", "--cap", "2")
        self.assertEqual(rc, 1)
        self.vast.offers = [BIG | {"dph_total": 0.20, "dph_base": 0.1, "inet_down_cost": 0.001, "inet_up_cost": 0.001}]
        rc, text = self.cli("run", "--cap", "4.5")
        self.assertEqual(rc, 0, text)
        self.assertIn("nothing rented", text)
        self.vast.offers = [BIG | {"inet_down_cost": 0.005, "inet_up_cost": 0.005, "dph_total": 0.3, "dph_base": 0.2}]
        rc, text = self.cli("rehearse", "--cap", "0.5", "--gpu", "RTX 4090")
        self.assertEqual(rc, 0, text)
        self.assertEqual(self.cli("rehearse", "--cap", "0.6")[0], 1)
        self.assertEqual(self.cli("run", "--cap", "9", "--gpu", "RTX 3060")[0], 1)
        self.assertFalse([x for x in self.vast.log if x[0] in ("PUT", "DELETE")])
        self.vast.machines[5] = {"id": 5, "label": "gpu-full-1-4090"}
        self.vast.machines[6] = {"id": 6, "label": "gpu-trial-1-4090"}
        self.assertIn("exists", self.cli("run", "--cap", "4.5")[1])
        self.assertEqual(self.cli("cleanup")[0], 0)
        self.assertEqual(list(self.vast.machines), [6])                 # the trial's machine is not ours

    def test_trial_py_passes_the_exit_code_on(self):
        r = subprocess.run([sys.executable, "-B", str(full.HERE / "trial.py"), "full", "run", "--cap", "1", "--key-file", str(self.dir / "none")], capture_output=True, text=True,
                           env={"RUSTDUCK_TRIAL_DIR": str(self.dir / "s2"), "HOME": str(self.dir), "PATH": "/usr/bin:/bin"})
        self.assertEqual((r.returncode, "no key" in r.stderr), (1, True), r.stderr)

    def test_the_trial_keeps_its_limits(self):
        self.assertEqual((T.LIMIT, T.DISK, T.TRAFFIC, T.MAX_TRAFFIC_PRICE, T.LABEL), (2.0, 32, (5.0, 0.5), 0.03, "gpu-trial-"))
        self.assertEqual(T.GPUS, {"RTX 4090": (0.60, 50), "RTX 5090": (0.90, 48)})
        self.assertEqual(T.Ledger(self.dir / "t.json", 99).limit, 2)
        self.assertEqual((T.TRIAL.disk, T.TRIAL.seconds(50)), (32, 86400))
        self.assertFalse(full.PREFIX.startswith(T.LABEL) or T.LABEL.startswith(full.PREFIX))

    # -------- the machine's side

    def test_data_in_storage_is_checked(self):
        files = {"a/x.rfp": {"bytes": 5}, "y.rfp": {"bytes": 6}}
        store = type("S", (), {"call": lambda *a: (200, {}, json.dumps({"files": files}).encode())})()
        with self.assertRaises(T.Stop):
            full.stored_data(store)
        old, full.launcher.CHECKSUMS["sources"] = full.launcher.CHECKSUMS["sources"], hashlib.sha256(b"x.rfp 5\ny.rfp 6\n").hexdigest()
        try:
            full.stored_data(store)
        finally:
            full.launcher.CHECKSUMS["sources"] = old

    def test_early_manifest(self):
        def info(n):
            return {"bytes": n, "sha256": f"h{n}", "parts": [f"h{n}"]}
        hashes = {f"ci9/s{n}.rfp {n} 1": info(n) for n in (7, 5, 9, 3, 6)} | {"pool8.rfp 400000000 1": info(400_000_000)}
        there = {"ci9/s7.rfp": 7, "ci9/s5.rfp": 5, "ci9/s9.rfp": 9, "ci9/s6.rfp": 6, "pool8.rfp": 400_000_000}
        store = type("S", (), {"head": lambda s, k: {"content-length": str(there[k]), "x-amz-meta-sha256": f"h{there[k]}"} if k in there else None})()
        self.assertEqual(list(full.early_manifest(store, hashes)["files"]), ["ci9/s7.rfp", "ci9/s5.rfp", "ci9/s6.rfp"])       # s3 is not there yet
        there["ci9/s6.rfp"] = 5     # another content
        self.assertEqual(list(full.early_manifest(store, hashes)["files"]), ["ci9/s7.rfp", "ci9/s5.rfp", "ci9/s9.rfp"])
        del there["ci9/s7.rfp"]
        with self.assertRaises(T.Stop):
            full.early_manifest(store, hashes)

    def test_go_retries_a_crash_and_not_a_stop_rule(self):
        text = (full.HERE / "full_remote.sh").read_text().replace("/root/kb64a", "$BOX")
        box = self.dir / "box"
        box.mkdir()
        (box / "r.sh").write_text(text)
        for codes, want, runs in (("1 1 0", 0, 3), ("3 0 0", 3, 1), ("1 1 1", 1, 3), ("0 0 0", 0, 1), ("1 3 0", 3, 2), ("143 0 0", 143, 1)):
            (box / "l.py").write_text(f"import sys\nc='{codes}'.split()\n"
                                      "p='n'\ntry: n=int(open(p).read())\nexcept OSError: n=0\nopen(p,'w').write(str(n+1))\nsys.exit(int(c[n]))\n")
            (box / "n").unlink(missing_ok=True)
            subprocess.run(["bash", str(box / "r.sh"), "go", "hash", "l.py"], env={"BOX": str(box), "KB64A_BOX": str(box), "KB64A_RETRY": "0", "PATH": "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin", "HOME": str(box)}, check=True)
            self.assertEqual((int((box / "run/full/ended").read_text()), int((box / "n").read_text())), (want, runs), codes)


def full_run(case, limit, lim=full.FULL, ledger=None, **kw):
    """`use` with a deadline of `limit` minutes; the words in kw belong to the pretend machine."""
    case.shell = Shell(case, **kw)
    return full.use(case.api, BIG | {"inet_down_cost": 0.005, "inet_up_cost": 0.005}, "RTX 4090", limit, lim, ledger or case.ledger, case.folder(), case.dir, "k", case.home,
                    make_shell=lambda f: case.shell, watchdog=case.dog)


def load_tests(loader, tests, pattern):
    s = unittest.TestSuite()
    s.addTests(Case(n) for n in Case.__dict__ if n.startswith("test_"))
    return s


if __name__ == "__main__":
    unittest.main()
