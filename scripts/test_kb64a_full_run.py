#!/usr/bin/env python3
"""Tests of kb64a_full_run.py with a stand-in trainer (seconds, no GPU)."""
import argparse
from decimal import Decimal as D
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest

STUB = r'''#!PYTHON
import os, re, struct, sys, time
from pathlib import Path
a = sys.argv[1:]
o = {k: v for k, v in zip(a, a[1:]) if k.startswith("--")}
here = Path(__file__).parent
if a[0] == "remap":
    Path(o["--out"]).write_text("init-remap"); print("wrote"); sys.exit()
if a[0] == "eval":
    print("H=1536 buckets=8 king-buckets=kb64-a val positions 10 loss 0.018000 mean|eval| 1.0cp"); sys.exit()
out = Path(o["--out"]); qat = "--ft-step" in a; fac = "--factorise" in a; smoke = "--max-batches" in a
print("kernels cuda (stub)" if "cuda" in sys.argv[0] else "kernels cpu")
if os.environ.get("NNUE_CUDA_REL_CHECK"):
    for i in range(4): print("rel-check backward: 5 rows, 5 segments, max diff", "2.00e-1" if i == 3 and (Path(__file__).parent / "wrong").exists() else "4.05e-6", "of 3.03e0, zero on one side only 0")
size, epochs, batch = int(o["--epoch-size"]), int(o["--epochs"]), int(o["--batch"])
seen = struct.unpack("<8s4Q", Path(o["--resume"]).read_bytes()[:40])[4] if "--resume" in a else 0
(here / "starts").open("a").write(f"{out.name} {seen}\n")
print("start val loss 0.018700 (quantized 0.018700) mean|eval| 1.0cp", flush=True)
fault = here / "fault"
w = int(o.get("--rel-width", 0)) * (3 if "--pawn-pairs" in a else 1); PAR = PARAMS + w      # one pretend row, three with pawn pairs
if w and "--init" in a and "smoke" not in o["--init"] and Path(o["--init"]).suffix == ".bin" and not Path(o["--init"] + ".rel").exists(): sys.exit("the rows are missing")
def net(path, data):
    path.write_bytes(data)
    if w: Path(str(path) + ".rel").write_bytes(bytes([(here / "big").exists() and 200 or 100, 0]) * w)
for k in range(seen // size + 1, 2 if smoke else epochs + 1):
    seen = -(-k * size // batch) * batch
    f = fault.read_text().split() if fault.exists() and not smoke else []
    print(f"progress {k}% 1M/2M pos, 0.90M pos/s (last 60 s), {'0.00' if k == 1 else '0.90'}M pos/s overall, ETA 00:00 UTC (5 min), train {'NaN' if f == ['nan', str(k)] else '0.016000'}", flush=True)
    if f == ["die", str(k)]: fault.unlink(); sys.exit(9)
    if f in (["hang", str(k)], ["nan", str(k)]): time.sleep(60)
    val = "0.019100" if f == ["bad", str(k)] else f"{0.0179 + abs(k - 2) * 1e-6:.6f}" if qat else "0.018000"
    net(out.with_suffix(f".e{k}.bin"), bytes([4 * k % 128, 0]) * PARAMS)
    n = PAR + fac * FAC
    if o.get("--checkpoint") != "/dev/null":
        out.with_suffix(".ckpt").write_bytes(struct.pack("<8s4Q", b"RFNNT2\0\0", 1536, 8 | 14 << 32 | fac << 40 | (3 if o["--head"] == "pairwise-skip" else 2) << 56, seen // batch, seen) + bytes([k]) * 12 * n)
    print(f"epoch {k} lr 1e-5 train 0.016000 val {val} (quantized {val}) mean|eval| 1.0cp 1 pos/s -> x", flush=True)
    time.sleep(0 if smoke else 0.15)
net(out, bytes(2 * PARAMS)); print("wrote")
'''


# Linux commands of the rented machine on a Mac.
MAC = """stat -c %s / > /dev/null 2>&1 || { stat() { shift 2; command stat -f "%N %z %m" "$@"; }; sha256sum() { shasum -a 256 "$@"; }; }; """


class Run(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        spec = importlib.util.spec_from_file_location("launcher", Path(__file__).with_name("kb64a_full_run.py"))
        self.q = q = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(q)
        t = Path(self.tmp.name).resolve()
        data = t / "data"
        for d in (data / "t80", t / "src"):
            d.mkdir(parents=True)
        for name in ("desktop", "rented"):
            q.MACHINES[name].update({
                "root": t / name, "lock": t / "gpu.lock", "cpu": t / "nnue-trainer", "gpu": t / "nnue-trainer-cuda",
                "remapper": t / "nnue-trainer", "manifest": t / "mix.txt", "init-full": t / "Hm1.bin",
                "remap-from": t / "final.bin", "remap-sample": t / "sample.bin", "prefix": [], "libraries": "",
                "held-out": [(data, "**/val*")], "val-g13": data / "val-g13.bin", "val-g19": data / "val-g19.bin",
                "val-t80-mar": data / "t80/val-t80-mar.bin"})
            (t / name).mkdir()
        q.SUB, q.BATCH, q.PARAMS, q.FACTORISER, q.NET_BYTES, q.FT_WEIGHTS = 1000, 16, 64, 8, 128, 32
        q.STALL, q.POLL, q.MIN_FREE = 2, 0.005, 0
        q.gpu_state = lambda: (self.watts, 60)
        q.free_bytes = lambda: 40 << 30     # not this machine's
        self.watts = 150.0
        for name in ("nnue-trainer", "nnue-trainer-cuda"):
            p = t / name
            p.write_text(STUB.replace("PYTHON", sys.executable).replace("PARAMS", "64").replace("FAC", "8"))
            p.chmod(0o755)
        m = q.MACHINES["desktop"]
        for k in ("val-g13", "val-g19", "val-t80-mar"):
            m[k].write_bytes(k.encode() * 200000)
        for k in ("init-full", "remap-from", "remap-sample"):
            m[k].write_text(k)
        self.sources = [t / "src" / f"s{i}.rfp" for i in range(116)]
        for p in self.sources:
            p.write_text(p.name)
        real = self.sources[0].with_name("real.rfp")    # one listed file is a link to another name, as pool8.bin is
        self.sources[0].rename(real)
        self.sources[0].symlink_to(real)
        m["manifest"].write_text("".join(f"{p}\n" for p in self.sources))
        q.CHECKSUMS = {k: q.sha256(m[k]) for k in ("cpu", "gpu", "val-g13", "val-g19", "val-t80-mar", "init-full", "remap-from", "remap-sample")}
        q.CHECKSUMS["init-remap"] = hashlib.sha256(b"init-remap").hexdigest()
        q.CHECKSUMS["sources"] = hashlib.sha256("".join(f"{p.resolve().name} {p.stat().st_size}\n" for p in self.sources).encode()).hexdigest()
        q.START = {"remap": "0.018700", "full": "0.018700"}
        for s in q.STAGES.values():
            s["ref"] = {k: D("0.018400") for k in s["ref"]}
        self.t = t

    def go(self, route="remap", machine="desktop", **kw):
        self.q.use(machine)
        self.q.make_remap()
        raw = json.dumps(self.q.make_pin(machine, route)).encode()
        (self.t / "pin").write_bytes(raw)
        args = argparse.Namespace(pin=self.t / "pin", pin_sha256=hashlib.sha256(raw).hexdigest(), power_ok=False, past_stop=False, last=None, wait=False, threads=None, loader_threads=None)
        vars(args).update(kw)
        return self.q.run(args)

    def shape(self, name):
        """The stand-ins as this shape's inputs."""
        q, t = self.q, self.t
        (t / name).write_text(name)
        q.SHAPES[name].update(init=t / name, sha256=q.sha256(t / name), bytes=128, start="0.018700")
        q.REL_ROWS, q.PAIR_ROWS = 1, 2
        q.NARROW = q.REL_NARROW = q.PAIR_NARROW = {k: (t / n, q.sha256(t / n)) for k, n in (("cpu", "nnue-trainer"), ("gpu", "nnue-trainer-cuda"))}
        q.AGENTS, q.SOURCE_LIST, q.DATA = t, t / "mix.txt", t
        q.PAIR_REF = {n: {k: "0.018600" for k in r} for n, r in q.PAIR_REF.items()}
        q.MACHINES["rented"]["init-full"] = t / name
        q.FULL_REF = {s: {k: "0.018000" for k in r} for s, r in q.FULL_REF.items()}
        q.SOURCE_SHA256 = q.source_sha256()
        if name == "both":      # its numbers stand beside the net
            q.RENTED = t
            for k in ("sha256", "start"):
                q.SHAPES[name].pop(k)
            (t / "inits").mkdir(exist_ok=True)
            (t / "inits/both.json").write_text(json.dumps({"sha256": q.sha256(t / name), "val_g13_quantized": "0.018700"}))
            (t / "done.json").write_text((t / "inits/both.json").read_text())

    def rented(self, name, fault=None, **kw):
        """A rented run, and what came home of it."""
        q = self.q
        self.shape(name)
        for p in (self.t / "rented").glob("full/*"):
            p.unlink()
        if fault:
            (self.t / "fault").write_text(fault)
        q.use("rented", name)
        raw = json.dumps(q.make_pin("rented", "full")).encode()
        (self.t / "pin").write_bytes(raw)
        rc = q.run(argparse.Namespace(**{"pin": self.t / "pin", "pin_sha256": hashlib.sha256(raw).hexdigest(), "power_ok": False, "past_stop": False, "last": None, "wait": False, "threads": 8, "loader_threads": 12} | kw))
        (self.t / "fault").unlink(missing_ok=True)
        home = self.t / f"kb64a-{name}/full"
        home.mkdir(parents=True)
        sys.path.insert(0, str(Path(__file__).parent))
        import kb64a_pull
        kb64a_pull.pull(["bash", "-c", MAC + 'eval "$0"'], str(q.RUN), home, {})
        return rc, home

    def desktop(self, name):
        q = self.q
        q.use("desktop", name)
        raw = json.dumps(q.make_pin("desktop", "full")).encode()
        (self.t / "pin2").write_bytes(raw)
        return q.run(argparse.Namespace(pin=self.t / "pin2", pin_sha256=hashlib.sha256(raw).hexdigest(), power_ok=False, past_stop=False, last=None, wait=True, threads=None, loader_threads=None))

    def test_every_shape_goes_on_at_home(self):
        for name, fault, last, starts in (
                ("skip", "die 6", None, ["main.bin 5008", "cont.bin 0", "qat.bin 0"]), ("both", None, "main", ["cont.bin 0", "qat.bin 0"]),
                ("h16", "die 1", None, ["main.bin 0", "cont.bin 0", "qat.bin 0"])):
            with self.subTest(name):
                rc, home = self.rented(name, fault, last=last)
                self.assertEqual(rc, 1 if fault else 0)
                with self.assertRaisesRegex(self.q.Stop, "not confirmed gone"):
                    self.q.adopt(name)
                (home / "rental-over.json").write_text('{"destroyed": true}')
                self.q.adopt(name)
                (self.t / "starts").unlink()
                self.assertEqual(self.desktop(name), 0, (home / "summary.log").read_text())
                got = (self.t / "starts").read_text().splitlines()
                self.assertEqual([x for x in got if "smoke" not in x], starts)
                self.assertEqual([x.split()[0] for x in got[:3]], ["smoke-cpu.bin", "smoke-gpu.bin", "smoke-qat.bin"])     # the new machine is tested first
                self.assertEqual((home / "qat.e2.wts").stat().st_size, 40 + 4 * 64)
                done = json.loads((home / "done.json").read_text())
                self.assertEqual(done["net"], str(home / "qat.e2.bin"))

    def test_relations_go_home_with_every_net(self):
        for name, w, fault, last, starts in (("rel512", 512, "die 6", None, ["main.bin 5008", "cont.bin 0", "qat.bin 0"]), ("rel256", 256, None, "main", ["cont.bin 0", "qat.bin 0"]),
                                             ("rel256", 256, None, None, [])):
            with self.subTest((name, last)):
                rc, home = self.rented(name, fault, last=last)
                self.assertEqual(rc, 1 if fault else 0)
                (home / "rental-over.json").write_text('{"destroyed": true}')
                if not fault:
                    self.assertEqual((home / "main.e32.bin.rel").stat().st_size, 2 * w)
                    (home / "main.e32.bin.rel").rename(home / "away")
                    with self.assertRaisesRegex(self.q.Stop, "missing"):
                        self.q.adopt(name)
                    (home / "away").rename(home / "main.e32.bin.rel")
                self.q.adopt(name)
                (self.t / "starts").unlink()
                self.assertEqual(self.desktop(name), 0, (home / "summary.log").read_text())
                got = (self.t / "starts").read_text().splitlines() if (self.t / "starts").exists() else []
                self.assertEqual([x for x in got if "smoke" not in x], starts)
                self.assertEqual((home / "qat.e2.wts").stat().st_size, 40 + 4 * (64 + w))
                done = json.loads((home / "done.json").read_text())
                self.assertEqual((done["rel_sha256"], done["rel_width"]), (self.q.sha256(home / "qat.e2.bin.rel"), w))
                self.assertFalse([p for p in home.glob("*.rel") if not p.with_suffix("").exists()])      # none without its net
                self.assertFalse(list(home.glob("smoke-*.rel")))
                home.rename(self.t / f"done-{name}-{last}")
                (self.t / f"kb64a-{name}").rmdir() if not list((self.t / f"kb64a-{name}").iterdir()) else None

    def test_pawn_pairs_two_stages_rented_and_at_home(self):
        self.q.SHAPES["h1024pp"]["hidden"] = 1536        # the stand-in's
        for fault, last, starts in ((None, None, []), ("die 6", None, ["main.bin 5008", "qat.bin 0"]), (None, "main", ["qat.bin 0"])):
            with self.subTest((fault, last)):
                rc, home = self.rented("h1024pp", fault, last=last)
                self.assertEqual(rc, 1 if fault else 0, (home / "summary.log").read_text())
                (home / "rental-over.json").write_text('{"destroyed": true}')
                if not fault:
                    self.assertEqual((home / "main.e32.bin.rel").stat().st_size, 2 * 3 * 512)
                self.q.adopt("h1024pp")
                (self.t / "starts").unlink(missing_ok=True)
                self.assertEqual(self.desktop("h1024pp"), 0, (home / "summary.log").read_text())
                got = (self.t / "starts").read_text().splitlines() if (self.t / "starts").exists() else []
                self.assertEqual([x for x in got if "smoke" not in x], starts)
                self.assertFalse((home / "cont.json").exists())
                self.assertTrue((home / "done.json").exists())
                home.rename(self.t / f"pp-{fault}-{last}")

    def test_wrong_rows_on_the_card_stop_the_run(self):
        self.q.SHAPES["h1024pp"]["hidden"] = 1536
        (self.t / "wrong").touch()
        rc, home = self.rented("h1024pp")
        self.assertEqual(rc, 1)
        self.assertIn("are not the processor's", (home / "summary.log").read_text())
        self.assertNotIn("main: start", (home / "summary.log").read_text())
        line = "rel-check forward: 16384 samples, 527779 relations, max diff 0.00e0 of 0.00e0\nrel-check backward: 33643 rows, 35987 segments, max diff 4.05e-6 of 3.03e0, zero on one side only 0\n"
        self.assertTrue(self.q.kernels_agree(2 * line))      # two lines of pawn-pairs/chk/hosta.log
        self.assertFalse(self.q.kernels_agree(line))
        self.assertFalse(self.q.kernels_agree(3 * line + line.replace("4.05e-6", "NaN")))
        self.assertFalse(self.q.kernels_agree(3 * line + line.replace("4.05e-6", "4.05e-4")))

    def test_the_pairs_lead(self):
        q = self.q
        q.SHAPES["h1024pp"]["hidden"] = 1536
        rc, home = self.rented("h1024pp")
        self.assertIn("lead", (home / "summary.log").read_text())
        home.rename(self.t / "first")
        q.LEAD = D("50")        # no net leads by half
        rc, home = self.rented("h1024pp")
        self.assertEqual(rc, q.EXIT_RULE)
        self.assertIn("STOPPED stop rule: main 8, lead over main's net", (home / "summary.log").read_text())
        q.use("rented", "full")
        self.assertEqual(q.ROUTES["full"], ["main", "cont", "qat"])

    def test_the_second_stage_afterwards(self):
        q = self.q
        for n in ("h1024pp", "h1024pp2"):
            q.SHAPES[n].update(hidden=1536, bytes=128)
        with self.assertRaisesRegex(q.Stop, "not at home"):
            self.q.AGENTS = self.t
            q.use("desktop", "h1024pp2")
        rc, home = self.rented("h1024pp")
        self.assertEqual(rc, 0)
        before = {p.name: p.read_bytes() for p in home.iterdir()}
        q.PAIR_ROWS = 2
        r = json.loads((home / "main.json").read_text())        # the stand-in starts every stage at 0.0187
        (home / "main.json").write_text(json.dumps(r | {"val-g13": "0.018700"}))
        before["main.json"] = (home / "main.json").read_bytes()
        (self.t / "starts").unlink()
        self.assertEqual(self.desktop("h1024pp2"), 0)
        new = self.t / "kb64a-h1024pp2/full"
        self.assertEqual([x for x in (self.t / "starts").read_text().splitlines() if "smoke" not in x], ["cont.bin 0", "qat.bin 0"])
        self.assertIn(f"cont: start --init {home}/main.e32.bin", (new / "summary.log").read_text())
        self.assertIn(f"qat: start --init {new}/cont.e16.bin", (new / "summary.log").read_text())
        self.assertTrue((new / "done.json").exists())
        self.assertEqual(before, {p.name: p.read_bytes() for p in home.iterdir()})      # only read
        (home / "main.e32.bin.rel").write_bytes(b"x")
        with self.assertRaisesRegex(q.Stop, "not the ones of its receipt"):
            q.use("desktop", "h1024pp2")

    def test_references_of_the_pairs(self):
        spec = importlib.util.spec_from_file_location("fresh", Path(__file__).with_name("kb64a_full_run.py"))
        q = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(q)
        self.assertEqual([sorted(r) for r in q.PAIR_REF.values()], [list(range(1, 33)), [4, 8, 12, 16], [1, 2, 3]])
        self.assertEqual(q.SHAPES["h1024"]["bytes"] + 2 * (q.REL_ROWS + q.PAIR_ROWS) * 512, 100969760 + 77768704)     # as the nets of pairs-s1 and -s2
        self.assertEqual(len(q.SOURCE_LIST.read_text().split()), 116)

    def test_rows_beyond_a_byte_stop_the_run(self):
        (self.t / "big").touch()
        rc, home = self.rented("rel256")
        self.assertEqual(rc, 1)
        self.assertIn("beyond 127", (home / "summary.log").read_text())

    def test_the_command_of_the_relation_shapes(self):
        q = self.q
        for name, want in (("rel256", ["--rel", "full", "--rel-width", "256", "--rel-clip", "127"]), ("h1024", ["--rel", "full", "--rel-width", "512", "--rel-clip", "127"]),
                           ("h1024pp", ["--rel", "full", "--rel-width", "512", "--rel-clip", "127"]), ("both", [])):
            self.shape(name)
            q.use("rented", name)
            c = q.command({"inputs": {"gpu": {"path": "g"}, "val-g13": {"path": "v"}}, "sources": []}, "qat", [], "o")
            self.assertEqual([x for i, x in enumerate(c) if x.startswith("--rel") or c[i - 1].startswith("--rel")], want)
            self.assertEqual(c[c.index("--head") + 1], "pairwise-skip")
            self.assertEqual(c[c.index("--hidden") + 1], "1024" if name.startswith("h1024") else "1536")
            self.assertEqual("--pawn-pairs near" in " ".join(c), name == "h1024pp")
            self.assertNotIn("--teacher-scores", c)

    def test_the_size_of_a_narrower_net(self):
        q = self.q
        size = lambda h: 2 * (64 * 768 * h + h + 8 * (2 * h + 1) + 8 * (16 * h + 16 + 32 * 16 + 32 + 32 + 1))
        self.assertEqual([size(1536), size(1024)], [q.SHAPES["both"]["bytes"], q.SHAPES["h1024"]["bytes"]])

    def test_damaged_net_is_not_taken_over(self):
        _, home = self.rented("skip", last="main")
        (home / "rental-over.json").write_text('{"destroyed": true}')
        (home / "main.e32.bin").write_bytes(b"x" * 128)
        with self.assertRaisesRegex(self.q.Stop, "not the one"):
            self.q.adopt("skip")

    def test_a_checkpoint_of_another_shape_is_refused(self):
        _, home = self.rented("both", "die 6")
        (home / "rental-over.json").write_text('{"destroyed": true}')
        self.shape("h16")
        (self.t / "kb64a-h16").mkdir()
        home.rename(self.t / "kb64a-h16/full")
        with self.assertRaisesRegex(self.q.Stop, "another net"):
            self.q.adopt("h16")

    def log(self):
        return (self.q.RUN / "summary.log").read_text()

    def test_whole_run_picks_the_best_qat_epoch(self):
        for route, first in (("remap", "cont"), ("full", "main")):
            with self.subTest(route):
                self.assertEqual(self.go(route), 0, self.log())
                r = self.q.RUN
                self.assertTrue(json.loads((r / "done.json").read_text())["net"].endswith("qat.e2.bin"))
                wts = (r / "qat.e2.wts").read_bytes()
                self.assertEqual((len(wts), wts[40:]), (40 + 4 * 64, bytes([2]) * 256))
                kept = sorted(int(p.suffixes[0][2:]) for p in r.glob(f"{first}.e*.bin"))
                self.assertEqual(kept, list(range(4, self.q.STAGES[first]["epochs"] + 1, 4)))
                self.assertFalse(list(r.glob("*.ckpt")) + list(r.glob("smoke-*.bin")) + list(r.glob("*.tmp")))
                self.assertEqual(self.go(route), 0)   # nothing left to do
                for p in r.iterdir():
                    p.unlink()

    def test_resumes_after_a_crash(self):
        for fault in ("die 6", "die 1", "die 2 qat"):
            with self.subTest(fault):
                (self.t / "starts").unlink(missing_ok=True)
                if fault.endswith("qat"):
                    self.q.STAGES["cont"]["epochs"] = 1
                    self.q.STAGES["cont"]["stop"] = {}
                (self.t / "fault").write_text(fault.replace(" qat", ""))
                self.assertEqual(self.go(), 1)
                (self.t / "fault").unlink(missing_ok=True)
                self.assertEqual(self.go(), 0, self.log())
                starts = [x for x in (self.t / "starts").read_text().splitlines() if "smoke" not in x]
                want = {"die 6": ["cont.bin 0", "cont.bin 5008", "qat.bin 0"], "die 1": ["cont.bin 0", "cont.bin 0", "qat.bin 0"],
                        "die 2 qat": ["cont.bin 0", "qat.bin 0", "qat.bin 1008"]}[fault]
                self.assertEqual(starts, want)
                for p in self.q.RUN.iterdir():
                    p.unlink()

    def test_stops(self):
        for fault, code, text in (("nan 3", 1, "training loss is NaN"), ("hang 3", 1, "no progress"),
                                  ("bad 8", 3, "stop rule: cont 8")):
            with self.subTest(fault):
                (self.t / "fault").write_text(fault)
                self.assertEqual(self.go(), code, self.log())
                self.assertIn(text, self.log())
                self.assertTrue((self.q.RUN / "cont.safe.ckpt").exists())
                (self.t / "fault").unlink()
                if code == 3:   # still stopped, until told to go on
                    self.assertEqual(self.go(), 3)
                self.assertEqual(self.go(past_stop=code == 3), 0, self.log())
                for p in self.q.RUN.iterdir():
                    p.unlink()

    def test_first_limit_of_the_second_stage_by_route(self):
        q = self.q
        row = ("0.016", "0.018530", "0.018530")     # 0.000130 behind the pretend 0.018400
        q.RUN = q.ROOT / "remap"
        q.stop_rule("cont", 4, row, False)
        q.RUN = q.ROOT / "full"
        with self.assertRaisesRegex(q.RuleStop, r"limit \+0.000100"):
            q.stop_rule("cont", 4, row, False)

    def test_refuses(self):
        self.watts = 275.0
        self.assertEqual(self.go(), 1)
        self.assertIn("150 W on Windows", self.log())
        self.watts = 150.0
        self.q.CHECKSUMS["cpu"] = "another"
        with self.assertRaisesRegex(self.q.Stop, "not the reviewed file"):
            self.go()
        self.q.CHECKSUMS["cpu"] = self.q.sha256(self.t / "nnue-trainer")
        with (self.t / "gpu.lock").open("a") as f:
            self.q.fcntl.flock(f, self.q.fcntl.LOCK_EX)
            self.assertEqual(self.go(), 75)
        for name in ("val-g19.bin", "t80/val-t80-mar.bin"):
            self.sources[5].unlink()
            self.sources[5].hardlink_to(self.t / "data" / name)
            with self.assertRaisesRegex(self.q.Stop, "held-out"):
                self.q.make_pin("desktop", "remap")

    def test_refuses_other_training_files(self):
        self.q.use("desktop")
        self.q.make_remap()
        lines = [f"{p}\n" for p in self.sources]
        for changed in (lines[1:], lines[1:] + lines[:1], lines + lines[:1]):
            (self.t / "mix.txt").write_text("".join(changed))
            with self.assertRaisesRegex(self.q.Stop, "not the 116|listed twice"):
                self.q.make_pin("desktop", "remap")

    def test_rented_machine(self):
        """No power limit, other binaries, relative training paths; but only the reviewed trainer source."""
        self.watts = 575.0
        q = self.q
        q.CHECKSUMS["cpu"] = q.CHECKSUMS["gpu"] = "built elsewhere"
        (self.t / "mix.txt").write_text("".join(f"src/{p.name}\n" for p in self.sources))
        q.SOURCE_SHA256 = "another"
        with self.assertRaisesRegex(q.Stop, "not the reviewed trainer source"):
            self.go(machine="rented")
        q.SOURCE_SHA256 = q.source_sha256()
        self.assertEqual(self.go(machine="rented"), 0, self.log())
        self.assertEqual(q.RUN, self.t / "rented/remap")

    def test_remap_needs_the_reviewed_inputs(self):
        (self.t / "sample.bin").write_text("another")
        self.q.use("desktop")
        with self.assertRaisesRegex(self.q.Stop, "sample.bin is not the reviewed file"):
            self.q.make_remap()

    def test_trainer_source_is_the_reviewed_one(self):
        self.assertEqual(self.q.source_sha256(), self.q.SOURCE_SHA256)


if __name__ == "__main__":
    unittest.main()
