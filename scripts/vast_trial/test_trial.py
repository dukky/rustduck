#!/usr/bin/env python3
"""Offline tests of trial.py against a pretend Vast (a local web server) and a pretend machine. Rents nothing, needs no key.

  python3 scripts/vast_trial/test_trial.py
"""
import json
import subprocess
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import trial  # noqa: E402

OFFER = {"id": 11, "gpu_name": "RTX 4090", "num_gpus": 1, "dph_total": 0.40, "dph_base": 0.39, "storage_cost": 0.15, "verification": "verified",
         "rentable": True, "rented": False, "is_bid": False, "cuda_max_good": 13.0, "reliability": 0.995, "cpu_cores_effective": 16, "cpu_ram": 64000,
         "disk_bw": 2000, "inet_down": 900, "inet_up": 900, "inet_down_cost": 0.01, "inet_up_cost": 0.01, "duration": 1e6, "cpu_name": "test", "geolocation": "XX"}


class Vast:
    """The parts of the API the script uses, with faults on request."""

    def __init__(self):
        self.offers, self.machines, self.log, self.faults, self.next, self.clock = [dict(OFFER)], {}, [], {}, 100, None
        vast = self

        class H(BaseHTTPRequestHandler):
            def log_message(self, *a):
                pass

            def go(self):
                n = int(self.headers.get("Content-Length") or 0)
                body = json.loads(self.rfile.read(n) or b"{}")
                code, out = vast.answer(self.command, self.path, body, self.headers.get("Authorization"))
                if code is None:            # drop the connection
                    self.close_connection = True
                    self.connection.close()
                    return
                raw = json.dumps(out).encode()
                self.send_response(code)
                self.send_header("Content-Length", str(len(raw)))
                self.end_headers()
                self.wfile.write(raw)
            do_GET = do_PUT = do_POST = do_DELETE = go

        self.srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
        self.base = f"http://127.0.0.1:{self.srv.server_port}"
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    def fault(self, kind):
        if self.faults.get(kind, 0) > 0:
            self.faults[kind] -= 1
            return True
        return False

    def answer(self, method, path, body, auth):
        if auth != "Bearer secret-key":
            return 401, {"success": False, "msg": "no"}
        self.log.append((method, path, body))
        path = path.rstrip("/")
        if self.fault("busy"):
            return 429, {"detail": "API requests too frequent"}
        if path == "/v0/users/current":
            return 200, {"credit": 5.0}
        if path == "/v0/bundles":
            return 200, {"offers": self.offers}
        if path == "/v1/instances":
            return 200, {"instances": list(self.machines.values())}
        if path.startswith("/v0/asks/"):
            if self.fault("taken"):
                return 410, {"success": False, "msg": "no_such_ask"}
            self.next += 1
            self.machines[self.next] = {"id": self.next, "label": body["label"], "actual_status": self.faults.get("status", "running"),
                                        "onstart": body["onstart"], "ssh_host": "h", "ssh_port": 1}
            if self.fault("lost answer"):
                return None, None
            return 200, {"success": True, "new_contract": self.next}
        i = int(path.rsplit("/", 1)[1])
        if i not in self.machines:
            return 404, {"success": False, "msg": "not found"}
        if method == "GET":
            return 200, {"instances": self.machines[i]}
        if method == "DELETE":
            if self.fault("destroy fails"):
                return 500, {"msg": "later"}
            del self.machines[i]
            return 200, {"success": True}
        want = body["state"]
        self.machines[i]["actual_status"] = "exited" if want == "stopped" else "loading" if self.faults.get("gpu gone") else "running"
        return 200, {"success": True}


REF = {f"check-{k}-{n}": {"losses": [0.02, 0.02, 0.0185, 0.0192, 0.0191], "net": "ab"} for k in trial.LAYOUTS for n in (8, 64)}
CHECK = "start val loss 0.020000 (quantized 0.020000) x\nepoch 1 lr 1e-6 train 0.018510 val 0.019202 (quantized 0.019099) mean|eval| 1cp 5 pos/s\n"


class Shell:
    """Answers the commands the script sends."""
    pubkey = "ssh-ed25519 AAAA trial"

    def __init__(self, vast, fail=(), hang=(), raises=None, own_timer=True, armed=True):
        self.vast, self.fail, self.hang, self.raises, self.own_timer, self.armed, self.at = vast, fail, hang, raises, own_timer, armed, None
        self.steps, self.sent = [], None

    def connect(self, inst):
        self.at = ("h", 1)
        return True

    def put(self, folder, names, timeout):
        self.sent = names
        return True

    def log(self, name):
        if name == "build":
            return "\n".join(f"{f['sha256']}  {n}" for n, f in MANIFEST["files"].items())
        if name.startswith("check"):
            return CHECK
        if name.startswith("profile"):
            return "prof 1500 batches: gpu 4.500 ms/batch = forward 1.0; host prep 1.000 ms, host wait 3.000 ms; wall 5.000 ms/batch\n"
        if name == "bullet-build":
            return 'source = "git+https://github.com/jw1912/bullet?rev=d8a6#' + "d" * 40 + '"\n'
        if name.startswith("bullet"):
            return "bullet 1.900M pos/s over 5.0 s\nbullet 5.000M pos/s over 40.0 s\nbullet-bench: done\n"
        if name in ("disk", "net"):
            return "2000000000 bytes copied, 1 s, 2.0 GB/s\n" if name == "disk" else "download 100000000 bytes/s, 5 bytes\n"
        if name.startswith("resume"):
            e = {"whole": (1, 2, 3, 4), "first": (1, 2), "second": (3, 4)}[name.split("-")[1]]
            start = 0.0188 if name.endswith("second") else 0.02
            return f"start val loss {start:.6f} (quantized {start:.6f}) x\n" + "".join(
                f"epoch {i} lr 1e-6 train 0.018 val {0.019 - i / 10000:.6f} (quantized {0.019 - i / 10000:.6f}) m\n" for i in e)
        return "".join(f"progress 1% 1M/2M pos, {r}M pos/s (last 5 s), 3M pos/s overall\n" for r in (0.5, 3.0, 3.0, 3.0, 3.9, 4.0, 4.1, 4.0, 4.0))

    def run(self, command, timeout=60):
        if self.raises and self.raises in command:
            self.raises = None
            raise trial.Interrupted("signal 15")
        if "armed" in command:
            return (0, f"{int(trial.now())}\n{int(trial.now())}\n") if self.armed else (1, "")
        if "remote.sh start" in command:
            self.steps.append(command.split("start ")[1].split()[0])
        if "destroy-now" in command and self.own_timer:
            self.vast.machines.clear()
        if "run.ckpt" in command and "sha256sum" in command:
            return 0, "c" * 64
        if "sha256sum check" in command:
            return 0, "ab"
        if command.startswith("cat /root/trial/out/"):
            name, ext = command.rsplit("/", 1)[1].rsplit(".", 1)
            if ext == "rc":
                return (1, "") if name in self.hang else (0, "1" if name in self.fail else "0")
            return 0, {"log": self.log(name), "time": "80 100 20", "gpu": "97, 50, 2000, 10501, 300, 450, 60, 5000\n" * 5, "load": "1 1 1"}[ext]
        return 0, ""


MANIFEST = {"files": {n: {"bytes": 1, "sha256": f"{i}" * 64} for i, n in enumerate(trial.FILES)}, "source_files": []}


class Dog:
    ended = False

    def terminate(self):
        self.ended = True


class Case(unittest.TestCase):
    def setUp(self):
        self.t = 1_800_000_000.0
        trial.now, trial.sleep = lambda: self.t, self.tick
        trial.say = lambda text: None
        self.dir = Path(tempfile.mkdtemp())
        self.vast = Vast()
        self.api = trial.Api("secret-key", self.vast.base)
        self.ledger = trial.Ledger(self.dir / "ledger.json", 2)
        self.dogs = []

    def tearDown(self):
        self.vast.srv.shutdown()
        self.vast.srv.server_close()

    def tick(self, s):
        self.t += s

    def dog(self, label, at, key):
        self.dogs.append(Dog())
        self.at = at
        return self.dogs[-1]

    def use(self, **kw):
        self.shell = Shell(self.vast, **kw)
        return trial.use(self.api, OFFER, "RTX 4090", 50, self.ledger, self.dir / f"r{len(self.dogs)}", self.dir, MANIFEST,
                         {"desktop": {"checks": REF}}, make_shell=lambda f: self.shell, watchdog=self.dog)

    def test_all_goes_well(self):
        r = self.use()
        self.assertEqual(r["problems"], [])
        self.assertEqual((self.vast.machines, r["destroyed"], r["destroyed_itself"], self.dogs[0].ended), ({}, True, True, True))
        self.assertTrue(all(row["desktop"]["ok"] and row["desktop"]["same_bytes"] for row in r["check"].values()))
        self.assertAlmostEqual(r["speed"]["q4-main"]["rate"], 4e6)
        self.assertEqual(r["resume"]["verdict"], "resumes")
        self.assertLess(self.ledger.total(), 0.5)
        r["prices"] = [0.4, 0.45, 0.6]
        text = trial.report([r])
        for want in ("Agrees with desktop: YES", "4.4 times the 1080 Ti", "Limited by: the GPU; batches from memory are +0.0% faster", "300 of 450 W, memory at 10501 MHz", "Stop and start: resumes", "12-hour route: 2.8 hours", "Against Bullet dddddddddddd", "0.80 times Bullet", "OURS IS SLOWER"):
            self.assertIn(want, text)
        self.assertNotIn("secret-key", json.dumps(r) + text)

    def test_destroyed_after_every_kind_of_failure(self):
        steps = ["build", "check-kb64-a-8", "profile", "q4-main", "disk", "resume-first", "resume-second", "bullet-build", "bullet-f32"]
        for kw in [{"fail": [s]} for s in steps] + [{"hang": [s]} for s in steps] + [{"own_timer": False}, {"armed": False}]:
            with self.subTest(kw):
                r = self.use(**kw)
                self.assertEqual((self.vast.machines, r["destroyed"]), ({}, True))
                self.assertTrue(r["problems"])
                self.assertLess(r["minutes"], 51)

    def test_bullet_cannot_cost_our_results(self):
        r = self.use(fail=["bullet-build"])
        self.assertEqual((r["resume"]["verdict"], len(r["speed"]), r["destroyed_itself"]), ("resumes", 5, True))
        self.assertEqual(len(r["problems"]), 1)
        keep, trial.BULLET_MINUTES = trial.BULLET_MINUTES, 50
        try:
            r = self.use()
        finally:
            trial.BULLET_MINUTES = keep
        self.assertIn("minutes were left", trial.report([r]))
        self.assertFalse([x for x in self.shell.steps if "bullet" in x])
        self.assertEqual(r["problems"], [])

    def test_signal_stops_everything_and_destroys(self):
        for at in ("tar xOf", "start check", "start profile", "destroy-now"):
            with self.subTest(at), self.assertRaises(trial.Interrupted):
                self.use(raises=at)
            self.assertEqual(self.vast.machines, {})

    def test_a_bug_in_the_script_still_destroys(self):
        self.shell = Shell(self.vast)
        self.shell.put = lambda *a: 1 / 0
        with self.assertRaises(ZeroDivisionError):
            trial.use(self.api, OFFER, "RTX 4090", 50, self.ledger, self.dir / "bug", self.dir, MANIFEST, {}, make_shell=lambda f: self.shell, watchdog=self.dog)
        self.assertEqual(self.vast.machines, {})

    def test_lost_answer_to_the_order(self):
        self.vast.faults["lost answer"] = 1
        r = self.use()
        self.assertEqual((r["problems"], self.vast.machines), ([], {}))
        self.assertEqual(sum(m == "PUT" and "/asks/" in p for m, p, _ in self.vast.log), 1)    # never ordered twice

    def test_offer_taken(self):
        self.vast.faults["taken"] = 1
        r = self.use()
        self.assertIn("renting refused", r["problems"][0])
        self.assertTrue(r["destroyed"])

    def test_never_starts(self):
        for status in ("loading", "exited"):
            self.vast.faults["status"] = status
            r = self.use()
            self.assertEqual((self.vast.machines, r["destroyed"]), ({}, True))
            self.assertLess(r["minutes"], 13)

    def test_gpu_taken_while_stopped(self):
        self.vast.faults["gpu gone"] = 1
        r = self.use()
        self.assertIn("did not come back", r["resume"]["verdict"])
        self.assertEqual(self.vast.machines, {})

    def test_destroy_is_repeated_and_failure_is_loud(self):
        self.vast.faults["destroy fails"] = 3
        self.assertTrue(self.use(own_timer=False)["destroyed"])
        self.vast.faults["destroy fails"] = 10000
        r = self.use(own_timer=False)
        self.assertFalse(r["destroyed"])
        self.assertFalse(self.dogs[-1].ended)
        self.assertAlmostEqual(r["cost_at_most"], trial.worst(OFFER, 50), 3)      # the worst case stays on the books
        self.vast.faults["destroy fails"] = 0
        a = type("A", (), {"label": trial.LABEL, "at": self.t, "key_file": None})
        key, trial.read_key, api, trial.Api = trial.read_key, lambda p: "secret-key", trial.Api, lambda k: self.api
        try:
            trial.watchdog(a)
        finally:
            trial.read_key, trial.Api = key, api
        self.assertEqual(self.vast.machines, {})

    def test_busy_server(self):
        self.vast.faults["busy"] = 3
        self.assertEqual(self.api.credit(), 5.0)

    def test_disagreement_is_reported(self):
        self.shell = None
        REF["check-kb64-a-64"]["losses"][3] += 0.0001
        try:
            r = self.use()
        finally:
            REF["check-kb64-a-64"]["losses"][3] -= 0.0001
        self.assertFalse(r["check"]["check-kb64-a-64"]["desktop"]["ok"])
        self.assertIn("NO or incomplete", trial.report([r]))

    def test_spending_limit(self):
        dear = OFFER | {"dph_total": 0.60}
        self.ledger.set("earlier", 1.5)
        with self.assertRaises(trial.Stop):
            trial.use(self.api, dear, "RTX 4090", 50, self.ledger, self.dir / "x", self.dir, MANIFEST, {}, make_shell=lambda f: Shell(self.vast), watchdog=self.dog)
        self.assertEqual((self.vast.log, self.dogs), ([], []))
        self.assertEqual(trial.Ledger(self.dir / "ledger.json", 99).limit, 2)
        # Both machines at their price limits, each with its worst case, fit together.
        caps = [trial.worst(OFFER | {"dph_total": c, "inet_down_cost": 0.03, "inet_up_cost": 0.03}, m) for c, m in trial.GPUS.values()]
        self.assertLess(sum(caps), trial.LIMIT)

    def test_offers_are_checked_again(self):
        bad = [{"verification": "unverified"}, {"num_gpus": 2}, {"dph_total": 0.7}, {"gpu_name": "RTX 4090 D"}, {"reliability": 0.9}, {"is_bid": True},
               {"cuda_max_good": 12.4}, {"cpu_cores_effective": 8}, {"disk_bw": 200}, {"cpu_ram": 16000}, {"inet_down_cost": 0.05}, {"rented": True}, {"duration": 3600}]
        self.vast.offers = [OFFER | b | {"id": 50 + i} for i, b in enumerate(bad)] + [OFFER | {"id": 1, "dph_total": 0.5, "gpu_name": "RTX_4090"}, dict(OFFER)]
        self.assertEqual([o["id"] for o in self.api.offers("RTX 4090", 0.6, 50)], [11, 1])

    def test_onstart(self):
        text = trial.onstart("ssh-ed25519 " + "A" * 68 + " trial", 1.8e9)
        self.assertLess(len(text), 4048)
        self.assertEqual(subprocess.run(["bash", "-n"], input=text, text=True).returncode, 0)
        self.assertNotIn("secret", text)

    def test_remote_commands_parse(self):
        self.assertEqual(subprocess.run(["bash", "-n", str(trial.HERE / "remote.sh")]).returncode, 0)

    def test_dry_run_rents_nothing(self):
        state, key = self.dir / "state", self.dir / "key"
        (state / "payload").mkdir(parents=True)
        man = {"files": {}, "source_files": []}
        for n in trial.FILES:
            (state / "payload" / n).write_text(n)
            man["files"][n] = {"bytes": len(n), "sha256": trial.hashlib.sha256(n.encode()).hexdigest()}
        (state / "payload" / "MANIFEST.json").write_text(json.dumps(man))
        ref = {"name": "x", "files": {n: man["files"][n]["sha256"] for n in ("check.bin", "init.bin", "sample.rfp")}, "checks": REF}
        (state / "reference-x.json").write_text(json.dumps(ref))
        key.write_text("secret-key\n")
        key.chmod(0o600)
        a = type("A", (), {"limit": 2, "rent": False, "key_file": key, "gpu": None})
        old, api = trial.STATE, trial.Api
        trial.STATE, trial.Api = state, lambda k: api(k, self.vast.base)
        try:
            trial.run(a)
            self.assertFalse([x for x in self.vast.log if x[0] in ("PUT", "DELETE")])
            (state / "payload" / "extra.txt").write_text("private")
            with self.assertRaises(SystemExit):
                trial.run(a)
            (state / "payload" / "extra.txt").unlink()
            key.chmod(0o644)
            with self.assertRaises(SystemExit):
                trial.run(a)
        finally:
            trial.STATE, trial.Api = old, api


if __name__ == "__main__":
    unittest.main()
