#!/usr/bin/env python3
"""The full-size kb64-a training run on one rented GPU, with money limits of its own (docs/archive/kb64a-full-run.md).
Runs on the desktop. Python standard library only; called as `trial.py full ...`.

  trial.py full run --cap DOLLARS            shows the machines, hours and worst cost; rents nothing
  trial.py full run --cap DOLLARS --rent     the run: rent, build, fetch the data, train, copy home, destroy
  trial.py full rehearse --cap DOLLARS [--rent]   the same on a cheap machine: at most $0.50 and 40 minutes in all
  trial.py full split --shape both --cap 2.70 [--rent]   another shape on interruptible machines, as far as the money goes (below)
  trial.py full attach                       goes on watching after this computer or this script stopped
  trial.py full cleanup                      destroys every machine this script ever labelled

The cap is for everything this mode ever rented (ledger-full.json, ledger-rehearsal.json); a machine counts with its worst
case until it is confirmed gone. The machine is destroyed by this script, by a watchdog process here, by a timer on the
machine itself, and by Vast when the credit is used up. Before training starts any failure destroys it at once. Once it trains, this
script destroys it only when the run has ended and everything is home with matching checksums, or at the deadline (forecast
plus 25%). If this script is stopped meanwhile, training goes on, the other safeguards stay, and `attach` takes over.

`split` (docs/kb64a-split-run.md) has its own ledger and never more than $5.60 in all. The deadline is where the money ends, so being cut off is
normal: a checkpoint comes home every 20 minutes and once more before the deadline, and our own GPU goes on from it. We pay our own bid. A machine that
is paused for 25 minutes is destroyed; the next one then goes on from the checkpoint at home, if the money still buys enough.
"""
import argparse
import fcntl
import hashlib
import json
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import kb64a_full_run as launcher  # noqa: E402
import kb64a_pull  # noqa: E402
import r2  # noqa: E402
import trial as T  # noqa: E402

PREFIX = "gpu-full-"        # not the trial's: its cleanup must never touch this run
# Disk in GB; traffic in GB down (data 128, image, compiler) and up (checkpoints and nets home); highest $/GB;
# reliability; Mbit/s down; GPU memory in MB.
FULL = T.Limits(PREFIX, 200, (140.0, 25.0), 0.03, 0.99, 800, 23000)
SMALL = T.Limits(PREFIX + "rehearsal-", 40, (8.0, 10.0), 0.01, 0.98, 300, 11000)
REHEARSAL_CAP, REHEARSAL_MINUTES = 0.50, 40
SPLIT = {bid: T.Limits(PREFIX + "split-", 170, (140.0, 34.0), 0.03, 0.98, 400, 15000, bid) for bid in (True, False)}
SMALL_BID = T.Limits(SMALL.label, 40, (8.0, 10.0), 0.01, 0.98, 300, 11000, True)
SPLIT_CAP, SPLIT_REHEARSAL, SPLIT_CREDIT = 5.60, 0.25, 0.06     # dollars: everything `split` ever rents, rehearsals included; one rehearsal; credit never touched
# Positions per second in the first and in the later stages, epoch ends included: the run of 23 December; the 4090 in the trial's proportion.
RATES = {"RTX 5090": (4.79e6, 5.0e6), "RTX 4090": (2.9e6, 3.05e6),
         # 29 December: the 5070 Ti measured with relations (1.99 million a second, here divided by that shape's 0.78); the 5080 measured without them, in the 5070 Ti's proportion
         "RTX 5070 Ti": (2.55e6, 2.55e6), "RTX 5080": (3.07e6, 3.07e6)}
EXTENDED_CAP = 4.80         # dollars: the most that `extend` accepts as a new cap
REFUSALS = 24               # orders that Vast refuses, or looks for a named machine in between, before the tool gives up
SHAPE_WAIT, ARM_WAIT = 2400, 1200    # seconds on a paid machine without a shape; without the small net's warm start
# The runs with relations have money of their own (ledger-rel.json): what is on the account, traffic included (owner, 27 Dec). They train as far as
# that goes and end at home; there is no top-up, no rehearsal on a rented machine and no end after a stage.
REL_CAP = 5.60      # the owner topped up $5 on 28 Dec, 19:33 UTC; about $2 stays on the account
# Runs with pawn pairs (2 January 2027): a ledger of their own (ledger-pairs.json). --cap says what one may cost; this is only the upper bound.
PAIR_CAP = 6.00
SPLIT_PULL, PAUSED, WORTH = 1200, 1500, 8e9     # seconds; seconds; positions below which another machine is not worth its set-up
# Highest price per hour with disk; positions per second in the first and in the later stages (trial, 23 December).
GPUS = {"RTX 4090": (0.60, 3.30e6, 3.50e6), "RTX 5090": (0.90, 5.50e6, 5.83e6)}
NEVER = (35115,)            # machines that failed us (28 December)
SMALLER = {"RTX 5070 Ti": (0.35, *RATES["RTX 5070 Ti"]), "RTX 5080": (0.45, *RATES["RTX 5080"])}      # only when named with --gpu; 16 GB
CHEAP = {g: 0.40 for g in ("RTX 3060", "RTX 3080", "RTX 3090", "RTX 4070", "RTX 4070S Ti", "RTX 4080", "RTX 4090")}
POSITIONS = [launcher.STAGES[x]["epochs"] * launcher.SUB for x in ("main", "cont", "qat")]


def positions():
    """Of each stage of the shape in use; 0 for a stage that it leaves out."""
    return [n if x in launcher.ROUTES["full"] else 0 for x, n in zip(("main", "cont", "qat"), POSITIONS)]


DATA_GB = 127.8
MARGIN = 1.25
PULL_EVERY = 1800
KEEP = {False: 5e9, True: 2e9}   # bytes of the booked traffic up that only the final files may use; by `small`
SLOW_AFTER = 1200           # seconds of training before its speed is judged
LAST = 900                  # seconds before the deadline: the last copy home, then the end
BOX = "/root/trial/kb64a"   # /root/kb64a is a link to it


class Left(Exception):
    """The machine trains on although this script ends."""


def price_cap(gpu):
    return (GPUS | SMALLER)[gpu][0]


def forecast(o, gpu):
    """Hours: getting ready, the data at half the promised speed, the training, the end."""
    _, first, later = GPUS[gpu]
    data = DATA_GB * 8000 / (min(float(o["inet_down"]), 8000) / 2) / 3600
    return 0.4 + data + POSITIONS[0] / first / 3600 + (POSITIONS[1] + POSITIONS[2] / T.QAT_SLOWER) / later / 3600 + 0.3


def plan(api, gpus):
    """Suitable offers as (dollars, offer, gpu, hours, minutes to the deadline), least total cost first: price x (set-up, download and
    training) + all the traffic. The price per hour alone would choose wrongly: 128 GB cost $0.17 to $1.54 on 23 December."""
    out = []
    for gpu in gpus:
        for o in api.offers(gpu, GPUS[gpu][0], 24 * 60, FULL):
            if re.search(r"E[57]-|GOLD [56]|Silver|EPYC 7[0-9][0-9]1", str(o.get("cpu_name")), re.I):
                continue        # too slow to feed a 5090: the forecast is from one beside a fast desktop processor
            h = forecast(o, gpu)
            dollars = h * T.hourly(o, FULL) + T.traffic(o, FULL)
            out.append((dollars, o, gpu, h, round(h * 60 * MARGIN)))
    return sorted(out, key=lambda x: (x[0], x[3]))


def data_hours(o):
    """128 GB at 60% of the promised speed, and never above 1.5 Gbit/s: one process gave 0.7 to 1, several are not measured yet."""
    return DATA_GB * 8000 / min(0.6 * float(o["inet_down"]), 1500) / 3600


def reach(o, gpu, minutes, done, stages, extra=0.0):
    """(positions trained in that many minutes, hours needed for all of `stages`), going on after `done` positions."""
    slower = launcher.SHAPES[launcher.SHAPE].get("speed", 1)
    first, later = (slower * x for x in RATES[gpu])
    if gpu == "RTX 5090" and re.search(r"EPYC 7\w*2\b", str(o.get("cpu_name"))):
        first, later = 0.85 * first, 0.85 * later       # Zen 2 needs 3.5 ms to prepare a batch (trial); a 5090 wants one every 3.3
    fixed = extra + 0.25 + data_hours(o) + 0.15                 # set-up and build, data, the last copy and half a checkpoint's distance
    left, trained, need, begin = minutes / 60 - fixed, 0.0, fixed, 0.0
    for n, rate in list(zip(positions(), (first, later, later * T.QAT_SLOWER)))[:stages]:
        todo = max(0.0, min(n, begin + n - done))
        begin += n
        h = min(max(left, 0), todo / rate / 3600)
        trained, left, need = trained + h * 3600 * rate, left - h, need + todo / rate / 3600
    return trained, need


def threads(o):
    """Threads that prepare batches and that unpack data, for the processor share of the offer. 4 and 8 fed a 5090 on fast 8-core processors;
    with 4 a 2 GHz server processor took 3.5 ms for a batch, more than the card. Neither number changes the net or the order of the data."""
    c = float(o.get("cpu_cores_effective") or 0)
    if launcher.rel_flags() and c < 24:     # relations need three to four times the preparation: 17 ms of one fast thread a batch
        return [6, 8]
    return [8, 16] if c >= 32 else [6, 12] if c >= 24 else [4, 8]


def money_minutes(o, dollars, lim):
    """How long the machine may live so that its worst case costs no more than this."""
    return int((dollars - T.traffic(o, lim)) / T.hourly(o, lim) * 60 - 5.01)


def split_plan(api, gpus, dollars, done, stages, lim, bid=None, extra=0.0):
    """Offers as (positions, offer, gpu, hours to the deadline, minutes to the deadline), most positions within the money first, less 2% per
    hour (a machine that is needed longer is lost more often); among equals the cheapest. The bid is the highest of 1.1 to 2 times the minimum that
    still pays for everything, or else costs at most 5% of the positions: losing the machine costs about a quarter of the money (set-up, data)."""
    out = []
    for gpu in gpus:
        found = {o["id"]: o for _ in range(3) for o in api.offers(gpu, price_cap(gpu), 24 * 60, lim)}     # one answer holds only some of them
        for o in found.values():
            if re.search(r"E[57]-|GOLD [56]|Silver|EPYC 7[0-9][0-9]1", str(o.get("cpu_name")), re.I):
                continue
            if bid and lim.bid and bid < float(o["min_bid"]) + 0.005:
                continue        # a named bid is never raised
            if launcher.rel_flags() and float(o.get("cpu_cores_effective") or 0) < 16 and o.get("machine_id") != T.ALSO:
                continue
            rows = []
            for x in ([o] if not lim.bid else [T.at_bid(o, bid, lim)] if bid else [T.at_bid(o, f * float(o["min_bid"]), lim) for f in (1.1, 1.15, 1.2, 1.25, 1.3, 1.35, 1.4, 1.5, 1.6, 1.7, 1.85, 2.0)]):
                minutes = money_minutes(x, dollars, lim)
                need = reach(x, gpu, 0, done, stages, extra)[1]
                minutes = min(minutes, round(need * 60 * MARGIN))
                if T.hourly(x, lim) <= price_cap(gpu):
                    rows.append((reach(x, gpu, minutes, done, stages, extra)[0], x, gpu, minutes / 60, minutes))
            every = sum(positions()[:stages]) - done
            whole_too = [r for r in rows if r[0] >= 0.999 * every]
            good = whole_too or [r for r in rows if r[0] >= 0.95 * rows[0][0] and r[0] > 0]
            if good:
                out.append(good[-1])
    whole = sum(positions()[:stages]) - done

    def key(row):
        hours = min(row[3], reach(row[1], row[2], 0, done, stages, extra)[1])
        return -round(row[0] / whole * (1 - 0.02 * hours), 2), hours * T.hourly(row[1], lim) + T.traffic(row[1], lim)
    return sorted(out, key=key)


def rehearsal_plan(api, gpus, lim=SMALL):
    out = [(T.worst(o, REHEARSAL_MINUTES, lim), o, gpu, REHEARSAL_MINUTES / 60, REHEARSAL_MINUTES)
           for gpu in gpus for o in api.offers(gpu, CHEAP[gpu], REHEARSAL_MINUTES, lim)]
    return sorted(out, key=lambda x: x[0])


# ---------------------------------------------------------------- what is sent

def stored_data(store):
    """The training files in R2 must be the shipped net's, in its order, before a machine is paid for."""
    files = json.loads(store.call("GET", "MANIFEST.json")[2])["files"]
    h = hashlib.sha256("".join(f"{k.rsplit('/', 1)[-1]} {f['bytes']}\n" for k, f in files.items()).encode())
    if h.hexdigest() != launcher.CHECKSUMS["sources"]:
        raise T.Stop(f"the {len(files)} files in R2 are not the shipped net's training files")


def early_manifest(store, hashes, n=3, most=300e6):
    """The n smallest training files that are whole in R2 already, with the checksums the uploader took at home."""
    files = {}
    for tag, f in hashes.items():
        key = tag.rsplit(" ", 2)[0]
        if f["bytes"] < most and (have := store.head(key)) and int(have.get("content-length", -1)) == f["bytes"] and have.get("x-amz-meta-sha256") == f["sha256"]:
            files[key] = f
    if len(files) < n:
        raise T.Stop(f"only {len(files)} small files are in R2 yet, {n} needed; try again later")
    few = sorted(files, key=lambda k: files[k]["bytes"])[:n]
    return {"part": r2.PART, "files": {k: files[k] for k in files if k in few}}


def at_home(home):
    """Positions of the run that are safe at home: finished stages and the last checkpoint."""
    done = 0
    for stage in launcher.ROUTES["full"]:
        ckpt = home / f"{stage}.safe.ckpt"
        if (home / f"{stage}.json").exists():
            done += launcher.STAGES[stage]["epochs"] * launcher.SUB
            continue
        return done + (launcher.checkpoint_seen(ckpt, stage) if ckpt.exists() else 0)
    return done


def begun_at(home):
    """Whether a run is there; the note of a machine that never trained is none."""
    return home.exists() and any(p.name != "rental-over.json" for p in home.iterdir())


def add_progress(folder, home):
    """What another machine needs to go on: everything of the run except what belongs to the last machine."""
    to = folder / "kb64a/run/full"
    shutil.rmtree(folder / "kb64a/run", ignore_errors=True)
    names = [p for p in sorted(home.iterdir()) if p.is_file() and not re.fullmatch(r"pin.*|ended|rental-over\.json|.*\.(part|tmp)|\..*", p.name)]
    if names:
        to.mkdir(parents=True)
    for p in names:
        shutil.copy(p, to / p.name)
        if launcher.sha256(to / p.name) != launcher.sha256(p):
            raise T.Stop(f"{p} changed while it was copied")


def over(home, result, gone):
    """The desktop may take the run over (kb64a_full_run.py adopt) only after this says that the machine is gone."""
    home.mkdir(parents=True, exist_ok=True)
    launcher.write_json(home / "rental-over.json", {"result": str(result), "destroyed": gone})


def make_payload(folder, split=False):
    """Everything for the machine except the data and the key. Only committed code leaves the house."""
    repo = HERE.parents[1]
    git = ["git", "-C", str(repo)]
    if subprocess.run([*git, "status", "--porcelain", "--", "scripts", "tools"], check=True, capture_output=True).stdout:
        raise T.Stop("scripts/ or tools/ differ from the commit")
    commit = subprocess.run([*git, "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()
    shutil.rmtree(folder, ignore_errors=True)
    (folder / "kb64a/val").mkdir(parents=True)
    subprocess.run([*git, "archive", "-o", str(folder / "kb64a/src.tar"), "--prefix=src/", "HEAD", "scripts", "tools"], check=True)
    shutil.copy(HERE / "remote.sh", folder / "remote.sh")
    home = launcher.M
    for key, name in [("val-g13", "val/val-g13.bin"), ("val-g19", "val/val-g19.bin"), ("val-t80-mar", "val/val-t80-mar.bin")] + ([] if split else [("init-full", "Hm1.bin")]):
        shutil.copy(home[key], folder / "kb64a" / name)
        if launcher.sha256(folder / "kb64a" / name) != launcher.CHECKSUMS[key]:
            raise T.Stop(f"{home[key]} is not the reviewed file")
    return commit


class Shell(T.Ssh):
    def __init__(self, folder):
        if (folder / "ssh-key").exists():       # attach
            self.key, self.known, self.at = folder / "ssh-key", folder / "known_hosts", None
            self.pubkey = self.key.with_suffix(".pub").read_text().strip()
        else:
            super().__init__(folder)

    def secret(self, text, path):
        """A key goes through the connection's input, never into a command line, a file here or a log."""
        r = subprocess.run(self.cmd(self.at, f"umask 077; cat > {path}"), input=text.encode(), capture_output=True, timeout=60)
        return r.returncode == 0

    def pull(self, folder, out, have):
        return kb64a_pull.pull(self.cmd(self.at, "")[:-1], folder, out, have)


# ---------------------------------------------------------------- the machine

class Machine(T.Machine):
    small = False           # the rehearsal

    def __init__(self, *a, home=None, **kw):
        super().__init__(*a, **kw)
        self.home, self.hash, self.begun = home, None, set()
        self.sent = 0           # bytes copied home so far
        self.job = None         # `split`: {"shape": ..., "last": the last stage or None}
        self.box = self.first = None        # `extend`: the time of the machine's own timer now and at first; `deadline` may be later
        self.timer_due, self.timer_next = False, 0
        self.slowest = 0        # seconds of the slowest copy home
        self.judged = False     # whether the speed was looked at; never on attach, where the first stage may be over

    @property
    def script(self):
        return "src/scripts/" + ("kb64a_rehearsal.py" if self.small else "kb64a_full_run.py")

    @property
    def lim(self):
        return (SMALL if self.small else SPLIT[True]) if self.job else SMALL if self.small else FULL      # only the traffic is used

    def last(self):
        """Seconds before the deadline when the last copy home begins."""
        return LAST if not self.job else max(300, min(LAST, 2 * self.slowest + 180))

    def wait_up(self, limit, since=0):
        """An interruptible machine may be stopped before anything was sent to it: ask for it again, as `watch` does later."""
        if not self.job:
            return super().wait_up(limit, since)
        end = T.now() + limit
        while True:
            try:
                return super().wait_up(min(120, end - T.now()), since)
            except T.Stop as e:
                if T.now() >= end or "not usable after" not in str(e):
                    raise
                inst = self.api.instance(self.id)
                if inst and inst.get("actual_status") in ("exited", "stopped"):
                    T.say("the machine was stopped; asking for a start")
                    try:
                        self.api.call("PUT", f"/v0/instances/{self.id}/", {"state": "running"})
                    except T.ApiError as x:
                        T.say(f"not now: {x}")

    def left(self):
        """Until the earliest of the timers: the last copy must be home before any of them destroys the machine."""
        return min(self.deadline, self.box or self.deadline) - T.now()

    def timer(self):
        """Moves the machine's own timer to the new deadline, as often as it takes. Until then the old time counts."""
        if not self.timer_due or T.now() < self.timer_next:
            return
        self.timer_next = T.now() + 120
        try:
            move_timer(self.sh, self.deadline)
            self.box, self.timer_due = self.deadline, False
            save(self.folder, box=self.box)
            T.say(f"the machine's own timer is at {time.strftime('%H:%M', time.gmtime(self.deadline))} UTC now")
        except T.Stop as e:
            T.say(f"PROBLEM, trying again: {e}")

    def prepare(self, payload, read_key):
        T.say("sending the files")
        if not self.sh.put(payload, ["remote.sh", "kb64a"], min(1800, self.left() - 60)):
            raise T.Stop("sending the files failed")
        rc, _ = self.sh.run(f"cd {BOX} && tar xf src.tar && ln -sfn {BOX} /root/kb64a")
        if rc:
            raise T.Stop("unpacking failed")
        do = f"{BOX}/src/scripts/vast_trial/full_remote.sh"
        self.step("build", ["bash", do, "build", *(["both"] if self.job else [])], 1200)
        if not self.sh.secret(read_key, f"{BOX}/r2.env"):
            raise T.Stop("sending the read key failed")
        self.begun.add("download")
        fast = ["env", f"DOWN_PROCS={min(8, 2 * self.job['threads'][0])}", "DOWN_WORKERS=4"] if self.job else []
        self.step("download", [*fast, "bash", do, "download", *(["3"] if self.small else [])], 600 if self.small else self.job["download"] if self.job else 3 * 3600)
        if self.job:
            if self.job.get("arm"):
                self.arm(do)
            self.choose()
            self.select(self.job["shape"])
            return
        log = self.step("pin", ["bash", do, "pin", self.script], 1200)
        self.pinned(log)

    def pinned(self, log):
        self.hash = log.split()[-2] if log.split()[-1:] == ["pin.json"] else ""
        if len(self.hash) != 64:
            raise T.Stop(f"no pin: {log[-300:]}")

    def send_init(self, shape):
        """A shape's warm start, checked here, with the numbers the launcher there checks it against."""
        sha, start = launcher.facts(shape)
        if launcher.sha256(launcher.SHAPES[shape]["init"]) != sha:
            raise T.Stop(f"{launcher.SHAPES[shape]['init']} is not the reviewed file")
        box = self.folder / f"init-{shape}"
        shutil.rmtree(box, ignore_errors=True)
        (box / "kb64a/inits").mkdir(parents=True)
        shutil.copy(launcher.SHAPES[shape]["init"], box / f"kb64a/inits/{shape}.bin")
        (box / f"kb64a/inits/{shape}.json").write_text(json.dumps({"sha256": sha, "val_g13_quantized": start}))
        if not self.sh.put(box, ["kb64a"], 300):
            raise T.Stop(f"sending the warm start of {shape} failed")

    def select(self, shape):
        """Trainers, warm start and pin of one shape."""
        do = f"{BOX}/src/scripts/vast_trial/full_remote.sh"
        self.send_init(shape)
        self.step("choose", ["bash", do, "choose", shape, launcher.SHAPES[shape]["h1"]], 120)
        self.pinned(self.step("pin", ["bash", do, "pin", self.script, "--shape", shape], 1200))

    def arm(self, do):
        """The combined small net first (about 25 minutes). Whatever goes wrong with it, the full net follows."""
        out = launcher.AGENTS / "kb64a-split/arm-both-s1"
        try:
            end = min(T.now() + ARM_WAIT, self.deadline - 3600)
            while not launcher.SHAPES["both"]["init"].with_name("done.json").exists():
                if T.now() > end:
                    raise T.Stop("its warm start is not ready")
                T.sleep(10)
            self.send_init("both")
            self.step("arm", ["bash", do, "arm", *self.job["threads"]], 2700)
            out.mkdir(parents=True, exist_ok=True)
            for name in ("train.log", "net.bin"):
                kb64a_pull.fetch(self.sh.cmd(self.sh.at, "")[:-1], f"{BOX}/arm", name, out)
            if (out / "net.bin").stat().st_size != launcher.SHAPES["both"]["bytes"]:
                raise T.Stop("the net has the wrong size")
            T.say(f"SMALL NET HOME: {out / 'net.bin'}, sha256 {launcher.sha256(out / 'net.bin')}")
        except (T.Stop, launcher.Stop, OSError, subprocess.TimeoutExpired) as e:
            T.say(f"NO SMALL NET: {e}")

    def wanted(self):
        """Another shape than the one that trains, named with `trial.py full shape NAME`; None if there is no wish."""
        if is_rel((self.job or {}).get("shape")):       # it has other money
            return None
        p = T.STATE / "split-shape"
        name = p.read_text().strip() if self.job and not self.small and p.exists() else None
        if name and not launcher.ready(name):       # go on training until it is there
            return None
        return name if name != (self.job or {}).get("shape") else None

    def switch(self, shape, have):
        """Stops the training, keeps what it made at home and starts another shape on the same machine."""
        home = launcher.AGENTS / f"kb64a-{shape}/full"
        if begun_at(home):
            T.say(f"NOT CHANGED to {shape}: {home} is not empty")
            (T.STATE / "split-shape").unlink()
            return
        T.say(f"changing from {self.job['shape']} to {shape}")
        try:
            self.copy(have, False)
        except (OSError, subprocess.TimeoutExpired) as e:
            T.say(f"PROBLEM: {e}")
        rc, _ = self.sh.run(f"cd {BOX}; kill $(cat go.pid); pkill -f '[k]b64a_full_run.py run'; sleep 5; pkill -9 -f '[n]nue-trainer-cuda train'; sleep 1; "
                            f"[ ! -e run/full ] || mv run/full run/old-$(date +%s); ! pgrep -f '[n]nue-trainer-cuda train'")
        if rc:
            raise T.Stop("the old training did not stop")
        launcher.use("desktop", shape)
        self.select(shape)
        over(self.home, f"stopped for {shape}", True)
        self.home, self.job = home, self.job | {"shape": shape}
        home.mkdir(parents=True, exist_ok=True)
        save(self.folder, job=self.job, home=str(home), hash=self.hash)
        have.clear()
        self.start()
        T.say(f"training {shape}")

    def choose(self):
        """With `--shape later` the shape is named while the data arrives (`trial.py full shape NAME`). Nothing before this depends on it."""
        if not self.job["shape"]:
            T.say("waiting for the shape: trial.py full shape NAME")
            end = min(T.now() + SHAPE_WAIT, self.deadline - 3600)
            p = T.STATE / "split-shape"
            while not p.exists() or not launcher.ready(p.read_text().strip()):
                if T.now() > end:
                    raise T.Stop("the warm start is not ready" if p.exists() else "nobody named a shape")
                T.sleep(10)
            self.job = self.job | {"shape": p.read_text().strip()}
            launcher.use("desktop", self.job["shape"])
            self.home = launcher.ROOT / "full"
            save(self.folder, job=self.job, home=str(self.home))
            T.say(f"the shape is {self.job['shape']}")
        (self.home / "rental-over.json").unlink(missing_ok=True)

    def start(self):
        more = f" --last {self.job['last']}" if self.job and self.job["last"] else ""
        if self.job:
            more += f" --threads {self.job['threads'][0]} --loader-threads {self.job['threads'][1]}"
        rc, out = self.sh.run(f"cd {BOX} && {{ nohup setsid bash src/scripts/vast_trial/full_remote.sh go {self.hash} {self.script}{more} >> run.out 2>&1 < /dev/null & echo $! > go.pid; }}")
        if rc:
            raise T.Stop(f"the training did not start: {out[-200:]}")

    def state(self):
        """'ended', 'runs' or 'gone' (neither: the machine was restarted, or the launcher killed); None without an answer."""
        rc, out = self.sh.run(f"cd {BOX}; if [ -e run/full/ended ]; then echo ended; elif grep -qs full_remote.sh /proc/$(cat go.pid)/cmdline; then echo runs; else echo gone; fi")
        return out.strip() if rc == 0 and out.strip() in ("ended", "runs", "gone") else None

    def copy(self, have, final):
        """Copies home within the traffic that was booked. None: the run goes on."""
        room = self.lim.traffic[1] * 1e9 - (0 if final else KEEP[self.small]) - self.sent
        if room <= 0:
            if final:
                raise T.Stop("the booked traffic is used up; copy the files by hand before the deadline")
            T.say("no more copies of checkpoints: the rest of the booked traffic is for the net")
            return None
        before, t = kb64a_pull.moved, T.now()
        try:
            code = self.sh.pull(f"{BOX}/run/full", self.home, have)
            self.slowest = max(self.slowest, T.now() - t)
            return code
        finally:
            self.sent += kb64a_pull.moved - before
            save(self.folder, sent=self.sent)

    def too_slow(self):
        """None while the speed is unknown, else '' or why the run cannot end before the deadline."""
        rc, out = self.sh.run(f"cd {BOX}/run/full && grep -h '^progress' main.log* | tail -5")
        rows = re.findall(r"% (\d+)M/\d+M pos, ([\d.]+)M pos/s \(last", out) if rc == 0 else []
        if len(rows) < 5:
            return None
        rate = statistics.median(float(r) for _, r in rows)
        hours = (sum(positions()) / 1e6 - int(rows[-1][0])) / max(rate, 0.01) / 3600
        left = (self.left() - LAST) / 3600
        if self.job:        # money that is spent on this machine buys more here than on the next one; the coordinator decides
            T.say(f"speed: {rate:.2f}M positions/s, {left:.1f} hours are left")
            return ""
        return f"too slow: {rate:.2f}M positions/s needs {hours:.1f} hours more, {left:.1f} are left" if hours > left else ""

    def missing(self, code):
        """What is not home yet, although the run has ended."""
        bad = [n for n in ("summary.log", "ended") if not (self.home / n).exists()]
        if code == 0:
            try:
                part = self.job["last"] if self.job else None
                done = json.loads((self.home / f"{part or 'done'}.json").read_text())
                net = self.home / done["net"].rsplit("/", 1)[-1]
                if launcher.sha256(net) != done["sha256"]:
                    bad.append(net.name)
                if "rel_sha256" in done and launcher.sha256(launcher.rel_of(net)) != done["rel_sha256"] or is_rel((self.job or {}).get("shape")) and "rel_sha256" not in done:
                    bad.append(launcher.rel_of(net).name)
                if part in (None, "qat") and not net.with_suffix(".wts").stat().st_size:
                    bad.append(net.with_suffix(".wts").name)
            except (OSError, ValueError, KeyError) as e:
                bad.append(f"done.json or its files ({e})")
        return bad

    def watch(self):
        """Copies home until the run has ended and is home, or the deadline comes. Returns the launcher's code or a word."""
        self.home.mkdir(parents=True, exist_ok=True)
        (self.home / "ended").unlink(missing_ok=True)
        have, last, starts, lost, woken, killed = {}, T.now(), 0, 0, 0, not self.small
        failed, quiet, every = 0, None, 60 if self.small else SPLIT_PULL if self.job and not is_rel(self.job["shape"]) else 3000 if is_pairs((self.job or {}).get("shape")) else PULL_EVERY       # with relations a checkpoint is half as big again
        begun, judged, hold, fails = T.now(), self.small or self.judged, 0, 0      # after a failed copy: wait 1, 2, 4 ... 30 minutes
        while self.left() > self.last():
            T.sleep(20 if self.small else 60)
            try:
                inst = self.api.instance(self.id)
                lost = 0 if inst else lost + 1
                if lost >= 5:
                    return "the machine is gone"
                if not inst:
                    continue
                if inst.get("actual_status") != "running":
                    quiet = quiet or T.now()
                    if self.job and T.now() - quiet >= PAUSED:
                        return "interrupted"
                    if T.now() - woken > 600:
                        T.say(f"the machine is {inst.get('actual_status')}; asking for a start")
                        woken = T.now()
                        self.api.call("PUT", f"/v0/instances/{self.id}/", {"state": "running"})
                    continue
                st = self.state() if self.sh.at else None
                if st is None:
                    quiet = quiet or T.now()
                    if self.job and T.now() - quiet >= PAUSED:
                        return "interrupted"        # it says that it runs, but nobody can reach it: it costs money and saves nothing
                    self.sh.connect(inst)
                    continue
                quiet = None
                if st == "gone" and self.first:         # it was restarted: look after its timer again
                    self.timer_due, self.timer_next = True, 0
                    if T.now() < self.first - LAST:
                        self.box = self.first
                self.timer()
                if self.wanted():
                    failed += 1
                    if failed > 3:
                        return "the shape could not be changed"
                    self.switch(self.wanted(), have)
                    failed, last, starts = 0, T.now(), 0
                    continue
                if st == "gone":
                    if starts >= (8 if self.job else 3):    # every pause of an interruptible machine ends the launcher
                        self.copy(have, True)
                        return "the launcher keeps dying"
                    starts += 1
                    T.say("the launcher is not running; starting it again from its checkpoint")
                    self.start()
                    continue
                if not killed and self.sh.run(f"[ -e {BOX}/run/full/main.safe.ckpt ] && pkill -9 -f '[n]nue-trainer-cuda train'")[0] == 0:
                    killed = True
                    T.say("killed the trainer on purpose")
                if not judged and st == "runs" and T.now() - begun >= SLOW_AFTER:
                    slow = self.too_slow()
                    judged = slow is not None
                    if slow:
                        return slow
                if T.now() >= hold and (st == "ended" or T.now() - last >= every):
                    fails += 1
                    hold = T.now() + min(1800, 60 * 2 ** (fails - 1))
                    code = self.copy(have, st == "ended")
                    last = T.now()
                    if code is not None:
                        bad = self.missing(code)
                        if not bad:
                            return code
                        T.say(f"not home yet: {bad}")
                        have.clear()
                    else:
                        fails = hold = 0
            except T.Interrupted:
                raise
            except Exception as e:      # the network, Vast, a damaged copy: try again; the deadline ends it
                T.say(f"PROBLEM, trying again: {type(e).__name__} {e}")
        T.say("the deadline is near: the last copy home")
        try:
            self.copy(have, True)
        except T.Interrupted:
            raise
        except Exception as e:
            T.say(f"PROBLEM: {type(e).__name__} {e}")
        return "deadline"


def save(folder, **kw):
    p = folder / "state.json"
    row = (json.loads(p.read_text()) if p.exists() else {}) | kw
    tmp = p.with_suffix(".tmp")
    tmp.write_text(json.dumps(row, indent=1))
    tmp.replace(p)
    return row


def finish(api, ledger, label, m, dog, price, extra, t0):
    """Destroys everything with this label; True once that is confirmed. Nothing may interrupt it."""
    for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(s, signal.SIG_IGN)
    ids, gone = {m.id} if m.id else set(), False
    try:
        ids |= {int(i["id"]) for i in api.labelled(label)}
        gone = True
    except T.ApiError as e:
        T.say(f"listing the machines: {e}")
    for i in ids:
        gone = api.destroy(i) and (gone or i == m.id)
    if gone:
        ledger.set(label, price * (T.now() - t0) / 3600 + extra)
        if m.id:
            dog.terminate()
        T.say(f"machine destroyed after {(T.now() - t0) / 60:.0f} minutes, at most ${ledger.rows[label]:.2f}")
    else:
        T.say(f"NOT CONFIRMED DESTROYED: {ids or label}. Look at https://cloud.vast.ai/instances/ NOW. The timers go on trying.")
    T.set_signals()
    return gone


def guard(api, ledger, folder, m, dog, row):
    """Watches a training machine to its end and destroys it; if this script is stopped, the machine trains on."""
    try:
        result = m.watch()
    except BaseException as e:
        raise Left(f"{type(e).__name__} {e}: the machine trains on until {time.strftime('%d %b %H:%M', time.gmtime(row['deadline']))} UTC at the latest. "
                   "Go on with: trial.py full attach") from None
    T.say(f"the run ended: {result}")
    gone = finish(api, ledger, row["label"], m, dog, row["price"], row["traffic"], row["start"])
    save(folder, phase="ended", result=result, destroyed=gone)
    if m.job:
        over(m.home, result, gone)
    return {"result": result, "destroyed": gone, "trained": not str(result).startswith("too slow"), "cost_at_most": ledger.rows[row["label"]]}


def use(api, offer, gpu, minutes, lim, ledger, folder, payload, read_key, home, make_shell=Shell, watchdog=T.start_watchdog, key_file=T.KEY, job=None):
    """Rents one machine, trains on it and destroys it."""
    folder.mkdir(parents=True)
    label, t0 = f"{lim.label}{int(T.now())}-{gpu.split()[1]}", T.now()
    shell = make_shell(folder)
    ledger.reserve(label, T.worst(offer, minutes, lim))
    deadline = t0 + 60 * minutes
    price, extra = T.hourly(offer, lim), T.traffic(offer, lim)
    m = Machine(api, shell, None, deadline, folder, {}, home=home)
    m.small, m.job = lim.label == SMALL.label, job
    row = save(folder, phase="setup", label=label, gpu=gpu, start=t0, deadline=deadline, price=price, traffic=extra, small=m.small, home=str(home), job=job)
    dog, trains, problem = watchdog(label, deadline + 60, key_file), False, None
    try:
        m.id = T.rent(api, offer, label, shell.pubkey, deadline, lim)
        T.say(f"rented {gpu} at ${price:.2f}/h: machine {m.id}; it ends at {time.strftime('%d %b %H:%M', time.gmtime(deadline))} UTC at the latest")
        save(folder, id=m.id)
        inst = m.wait_up(900)
        if float(inst.get("dph_total") or 0) > price * 1.02 + 0.005:
            raise T.Stop(f"the machine costs ${float(inst['dph_total']):.3f} an hour, the offer said ${price:.3f}")
        m.prepare(payload, read_key)
        m.start()
        row = save(folder, phase="training", hash=m.hash)
        trains = True
        T.say("training")
    except (T.Stop, T.ApiError, T.Interrupted) as e:
        T.say(f"PROBLEM: {e}")
        problem = e
    finally:
        if not trains:
            # Before the download only the image and the compiler were fetched, as in the trial; nothing after a refused order.
            fetched = extra if "download" in m.begun else 0 if str(problem).startswith("renting refused") else T.traffic(offer)
            gone = finish(api, ledger, label, m, dog, price, fetched, t0)
            save(folder, phase="ended", result=str(problem), destroyed=gone)
            if gone and str(problem).startswith("renting refused"):
                dog.terminate()     # a clear no: there is nothing to guard
            if job and m.home:
                over(m.home, problem, gone)
    if isinstance(problem, T.Interrupted):
        raise problem
    if problem:
        return {"result": str(problem), "destroyed": gone, "trained": False, "cost_at_most": ledger.rows[label]}
    return guard(api, ledger, folder, m, dog, row)


# ---------------------------------------------------------------- commands

def is_rel(shape):
    return bool(launcher.SHAPES.get(shape, {}).get("rel"))


def is_pairs(shape):
    return bool(launcher.SHAPES.get(shape, {}).get("pairs"))


def rel_money(shape):
    """Ledger and upper bound of a run with relations."""
    return (T.STATE / "ledger-pairs.json", PAIR_CAP) if is_pairs(shape) else (T.STATE / "ledger-rel.json", REL_CAP)


def ledger_for(small, cap=None, split=False, shape=None):
    """The cap has no default: whoever rents says how much. `attach` only books what is spent and needs none."""
    if split and is_rel(shape):
        path, most = rel_money(shape)
        if cap is not None and cap > most:
            raise T.Stop(f"the run with relations may cost ${most:.2f} at most, not ${cap:.2f}")
        return T.Ledger(path, cap or 0.0, most)
    if split:
        if cap is not None and cap > SPLIT_CAP:
            raise T.Stop(f"the split run may cost ${SPLIT_CAP:.2f} at most, not ${cap:.2f}")
        return T.Ledger(T.STATE / "ledger-split.json", cap or 0.0, SPLIT_CAP)
    if small and cap is not None and cap > REHEARSAL_CAP:
        raise T.Stop(f"a rehearsal may cost ${REHEARSAL_CAP:.2f} at most, not ${cap:.2f}")
    cap = 0.0 if cap is None else cap
    return T.Ledger(T.STATE / ("ledger-rehearsal.json" if small else "ledger-full.json"), cap, cap)


def connect_api(key_file):
    key = T.read_key(key_file)
    if key is None:
        raise T.Stop(f"no key in {key_file}")
    return T.Api(key)


def alone():
    T.STATE.mkdir(parents=True, exist_ok=True)
    lock = open(T.STATE / "lock-full", "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        raise T.Stop("another full run or rehearsal is being watched already") from None
    return lock


def order(a, small):
    ledger, lim = ledger_for(small, a.cap), SMALL if small else FULL
    api = connect_api(a.key_file)
    lock = alone()
    if api.labelled(PREFIX):
        raise T.Stop("a machine of this mode exists: use attach, or cleanup")
    gpus = a.gpu or list(CHEAP if small else GPUS)
    if set(gpus) - set(CHEAP if small else GPUS):
        raise T.Stop(f"no measured speed or price for {gpus}")
    rows = (rehearsal_plan if small else plan)(api, gpus)
    if not rows:
        raise T.Stop("no suitable machine now")
    print("card      $/hour  hours  traffic    total  worst case  Mbit/s  place, processor        (least total first)")
    for _, o, gpu, h, minutes in rows[:8]:
        print(f"{gpu:9} {T.hourly(o, lim):6.2f} {h:6.1f}  ${T.traffic(o, lim):6.2f}  ${h * T.hourly(o, lim) + T.traffic(o, lim):6.2f}     ${T.worst(o, minutes, lim):6.2f}  {o['inet_down']:6.0f}  {o.get('geolocation')}, {o.get('cpu_name')}")
    credit, spent = float(api.credit()), ledger.total()
    print(f"Spent by this mode so far, at most: ${ledger.total():.2f} of ${ledger.limit:.2f}. Credit: ${credit:.2f}")

    def fits(o, minutes):
        w = T.worst(o, minutes, lim)
        return ledger.total() + w <= ledger.limit and w + 0.10 <= credit - (ledger.total() - spent)

    good = [x for x in rows if fits(x[1], x[4])]
    if not good:
        raise T.Stop(f"no machine fits: the cheapest worst case is ${min(T.worst(x[1], x[4], lim) for x in rows):.2f}, and both the cap and the credit must cover it")
    if not a.rent:
        print(f"Dry run: nothing rented. The best that fits: {good[0][2]} at ${T.hourly(good[0][1], lim):.2f}/h, at worst ${T.worst(good[0][1], good[0][4], lim):.2f}.")
        return 0
    values, _ = r2.read_env(r2.ENV, "READ")
    early = None
    if small and a.early:
        early = early_manifest(r2.R2(*values), json.loads((r2.STATE / "hashes.json").read_text()))
        print("Before the upload is complete, with only: " + ", ".join(early["files"]))
    else:
        stored_data(r2.R2(*values))
    read_key = "".join(f"{n}={x}\n" for n, x in zip(("R2_ACCOUNT_ID", "R2_READ_KEY_ID", "R2_READ_SECRET"), values))
    payload = T.STATE / "full-payload"
    commit = make_payload(payload)
    if early:
        (payload / "kb64a/MANIFEST.json").write_text(json.dumps(early))
    T.set_signals()
    top = T.STATE / "results-full" / time.strftime("%Y%m%d-%H%M%S")
    print(f"Code: commit {commit}. Logs and state: {top}")
    home = T.STATE / "rehearsal-home" if small else launcher.MACHINES["desktop"]["root"] / "full"
    if home.exists() and any(home.iterdir()):
        raise T.Stop(f"{home} is not empty; move the earlier run away first")
    for i, (_, o, gpu, _, minutes) in enumerate(good[:3]):
        if not fits(o, minutes):        # an earlier machine of this loop has cost something
            break
        r = use(api, o, gpu, minutes, lim, ledger, top / str(i), payload, read_key, home, key_file=a.key_file)
        if r["trained"] or not r["destroyed"]:
            break
    del lock
    return verdict(r, home, small)


def training():
    """Machines of `split` that train, as (state file, state)."""
    rows = [(p, json.loads(p.read_text())) for p in sorted((T.STATE / "results-full").glob("*/*/state.json"))]
    return [(p, r) for p, r in rows if r["phase"] == "training" and r.get("job")]


def m_home(top, home):
    """Where the newest machine's run is at home: the shape may have been named or changed while it was rented."""
    rows = sorted(top.glob("*/state.json")) if top else []
    row = json.loads(rows[-1].read_text()) if rows else {}
    if row.get("small") or row.get("home") in (None, "None"):
        return home
    launcher.use("desktop", row["job"]["shape"])
    return Path(row["home"])


def split(a, make_shell=Shell, watchdog=T.start_watchdog):
    """The first machine and, when one is lost, the next, until the stages are done or the money is."""
    if is_rel(a.shape) and (a.arm or a.rehearse or a.stages != "all"):
        raise T.Stop("a run with relations goes as far as the money, and the desktop goes on: no --arm, --rehearse or --stages")
    if "after" in launcher.SHAPES.get(a.shape, {}):
        raise T.Stop(f"{a.shape} is for our own card: scripts/full-net-0102.sh {a.shape}")
    if is_pairs(a.shape) and a.rent and not a.on_demand:
        raise T.Stop("a run with pawn pairs rents only machines that nobody can take away: add --on-demand")
    if a.lease_hours is not None and not (a.machine and a.on_demand and a.machines == 1 and a.lease_hours > 0):
        raise T.Stop("--lease-hours is for one named machine at its full price: --machine ID --machines 1 --on-demand")
    small, lim = a.rehearse, (SMALL_BID if not a.on_demand else SMALL) if a.rehearse else SPLIT[not a.on_demand]
    ledger = ledger_for(small, a.cap, True, a.shape)
    later, shapes = a.shape == "later", [n for n in launcher.SHAPES if n != "full" and not is_rel(n)]
    if later and (small or a.go_on):
        raise T.Stop("a rehearsal and --go-on need the shape now")
    pending = not later and not launcher.ready(a.shape)      # named, but its warm start is still being trained: it is sent after the download
    if pending and (small or a.go_on):
        raise T.Stop(f"the warm start of {a.shape} is not ready")
    if pending:
        print(f"The warm start of {a.shape} is not there yet; the machine waits for it after the download, {SHAPE_WAIT // 60} minutes at most.")
    for n in shapes if later else [a.shape] if pending else []:
        full = launcher.AGENTS / f"kb64a-{n}/full"
        if begun_at(full):
            raise T.Stop(f"{full} is not empty; move it away first")
    later = later or pending
    if not later:
        launcher.use("desktop", a.shape)
        if launcher.sha256(launcher.SHAPES[a.shape]["init"]) != launcher.facts(a.shape)[0]:
            raise T.Stop(f"{launcher.SHAPES[a.shape]['init']} is not the reviewed file")
    stages = 1 if a.stages == "main" else 3
    whole = sum(positions()[:stages])
    home = T.STATE / f"rehearsal-home-{a.shape}" if small else launcher.AGENTS / f"kb64a-{a.shape}/full"
    api = connect_api(a.key_file)
    lock = alone() if a.rent else None      # a dry run must not stand in the way of an order
    if api.labelled(PREFIX):
        if a.rent:
            raise T.Stop("a machine of this mode exists: use attach, end or cleanup")
        for p, row in training():       # what an order could use once that machine is given back
            ledger.rows[row["label"]] = row["price"] * (T.now() - row["start"]) / 3600 + row["traffic"]
            print(f"Machine {row['id']} still trains; this counts it as given back now, at ${ledger.rows[row['label']]:.2f}.")
    used = begun_at(home)
    if (home / "pin.json").exists() and json.loads((home / "pin.json").read_text()).get("machine") == "desktop":
        raise T.Stop(f"the desktop has taken {home} over already")
    if used and (small or not a.go_on):
        raise T.Stop(f"{home} is not empty; " + ("move it away first" if small else "--go-on continues that run, else move it away first"))
    gpus = a.gpu or (["RTX 5090"] if is_pairs(a.shape) else list(CHEAP if small else GPUS))
    if set(gpus) - set(CHEAP if small else GPUS | SMALLER):
        raise T.Stop(f"no measured speed or price for {gpus}")
    only = T.Limits(lim.label, lim.disk, lim.traffic, lim.traffic_price, a.reliability or lim.reliability, lim.inet_down, lim.gpu_ram, lim.bid)
    only.machine, only.lease = a.machine, a.lease_hours
    seen, no, r, top, turn, refused = set(NEVER), set(), None, None, 0, 0       # machines that were lost; offers that were refused
    if a.rent:      # everything slow comes before the offers are read: a cheap one lasts seconds
        values, _ = r2.read_env(r2.ENV, "READ")
        stored_data(r2.R2(*values))
        read_key = "".join(f"{n}={x}\n" for n, x in zip(("R2_ACCOUNT_ID", "R2_READ_KEY_ID", "R2_READ_SECRET"), values))
        payload = T.STATE / "split-payload"
        commit = make_payload(payload, True)
        T.set_signals()
        top = T.STATE / "results-full" / time.strftime("%Y%m%d-%H%M%S")
        print(f"Code: commit {commit}. Logs and state: {top}", flush=True)

    if a.rent:
        (T.STATE / "split-shape").unlink(missing_ok=True)       # an old one must not name this run's shape
        if pending:
            (T.STATE / "split-shape").write_text(a.shape)

    def money():
        return min(ledger.limit - ledger.total(), float(api.credit()) - SPLIT_CREDIT - a.reserve, SPLIT_REHEARSAL if small else rel_money(a.shape)[1] if is_rel(a.shape) else SPLIT_CAP)

    while turn < (1 if small else a.machines):
        if not small and turn and (T.STATE / "split-shape").exists() and launcher.ready((T.STATE / "split-shape").read_text().strip()):        # an earlier machine was lost after a shape was named
            a.shape, later = (T.STATE / "split-shape").read_text().strip(), False
            launcher.use("desktop", a.shape)
            home = launcher.ROOT / "full"
        done, dollars = 0 if small or later else at_home(home), money()
        if done >= whole:
            print("Everything asked for is at home already.")
            return 0
        rows = rehearsal_plan(api, gpus, lim) if small else split_plan(api, gpus, dollars, done, stages, only if a.machine and turn == 0 else lim, a.bid, 0.45 if a.arm and turn == 0 else 0.0)
        if a.lease_hours:       # whatever was asked for: the host must keep the machine an hour longer than our deadline
            rows = [x for x in rows if float(x[1].get("duration") or 0) >= 60 * (x[4] + 60)]
        fresh = [x for x in rows if x[1]["id"] not in no]      # the same machine often has another offer; the list may be stale for a while
        no = no if fresh else set()
        rows = [x for x in fresh or rows if x[1].get("machine_id") not in seen and T.worst(x[1], x[4], lim) <= dollars and (small or x[0] >= min(WORTH, whole - done))]
        print(f"At home: {done / 1e9:.1f} of {whole / 1e9:.1f} billion positions. Spent, at most: ${ledger.total():.2f} of ${ledger.limit:.2f}. Credit: ${float(api.credit()):.2f}. Usable now: ${dollars:.2f}")
        if not rows and a.machine and turn == 0 and 0 < refused < REFUSALS:
            refused += 1        # its last offer went away a moment ago; the host's next one may come
            T.sleep(5)
            continue
        if not rows:
            print(f"Machine {a.machine} is not offered now, or not worth it." if a.machine and turn == 0 else "No machine is worth its set-up within this money.")
            break
        print("card      bid (minimum)  $/hour  traffic  worst case  hours at most  positions  part  Mbit/s  place, processor")
        for n, o, gpu, h, minutes in rows[:8]:
            n = 0 if small else n
            bid = f"{o['bid']:.3f} ({float(o['min_bid']):.3f})" if lim.bid else "on demand"
            print(f"{gpu:9} {bid:13}  {T.hourly(o, lim):6.3f}  ${T.traffic(o, lim):6.2f}     ${T.worst(o, minutes, lim):6.2f}         {h:6.1f}  {n / 1e9:7.1f}B  {100 * (done + n) / whole:3.0f}%  {o['inet_down']:6.0f}  {o.get('machine_id')} {o.get('geolocation')}, {o.get('cpu_name')}, {float(o.get('reliability') or 0):.3f}")
        if not a.rent:
            print("Dry run: nothing rented. The first line would be taken.")
            return 0
        if not small and home and home.exists():
            add_progress(payload, home)
        _, o, gpu, _, minutes = rows[0]
        o = o | {"queue": True} if a.queue and lim.bid else o
        job = {"shape": None if later else a.shape, "last": "main" if stages == 1 and not small else None, "arm": a.arm and not small and turn == 0, "threads": threads(o), "download": round(min(3 * 3600, 2 * 3600 * data_hours(o) + 600))}
        r = use(api, o, gpu, minutes, lim, ledger, top / f"{turn}-{refused}", payload, read_key, None if later else home, make_shell, watchdog, a.key_file, job)
        if not r["destroyed"]:
            break
        if str(r["result"]).startswith("renting refused") and refused < REFUSALS:      # somebody was faster; read the offers again
            refused += 1
            no.add(o["id"])
            T.sleep(2)
            continue
        seen.add(o.get("machine_id"))
        turn += 1
        if r["trained"] and r["result"] not in ("interrupted", "the machine is gone", "the launcher keeps dying"):
            break
    del lock
    home = m_home(top, home)
    if r is None:
        return 1
    code = verdict(r, home, small)
    if not small and code != 3:
        n = at_home(home)
        print(f"At home: {n / 1e9:.1f} of {sum(positions()) / 1e9:.1f} billion positions of the whole recipe; the desktop goes on (docs/kb64a-split-run.md).")
        return 0 if r["result"] in (0, "deadline") else 1
    return code


def verdict(r, home, small):
    print(f"Result: {r['result']}. Machine {'destroyed' if r['destroyed'] else 'NOT CONFIRMED DESTROYED'}. At most ${r['cost_at_most']:.2f}. Files: {home}")
    if not r["destroyed"]:
        return 3
    if small and r["trained"]:
        again = bool(list(home.glob("*.log2"))) and "--resume" in (home / "summary.log").read_text()
        print("The killed trainer " + ("went on from its checkpoint." if again else "was NOT seen to go on."))
        return 0 if r["result"] == 0 and again else 1
    return 0 if r["result"] == 0 else 1


def attach(a, make_shell=Shell, watchdog=T.start_watchdog):
    lock = alone()
    rows = [(p, json.loads(p.read_text())) for p in sorted((T.STATE / "results-full").glob("*/*/state.json"))]
    rows = [(p, r) for p, r in rows if r["phase"] != "ended"]
    if not rows:
        raise T.Stop("no run to go on with")
    p, row = rows[-1]
    api, ledger = connect_api(a.key_file), ledger_for(row["small"], split=bool(row.get("job")), shape=(row.get("job") or {}).get("shape"))
    m = Machine(api, make_shell(p.parent), row.get("id"), row["deadline"], p.parent, {}, home=Path(row["home"]))
    m.small, m.hash, m.sent = row["small"], row.get("hash"), row.get("sent", 0)
    m.judged, m.job = True, row.get("job")
    if row.get("first"):
        m.first, m.box = row["first"], row["box"]
        m.timer_due = m.box != m.deadline
    if m.job and m.job["shape"]:
        launcher.use("desktop", m.job["shape"])
    dog = watchdog(row["label"], row["deadline"] + 60, a.key_file)
    T.set_signals()
    if row["phase"] == "setup":     # stopped before the training began: nothing to keep
        gone = finish(api, ledger, row["label"], m, dog, row["price"], row["traffic"], row["start"])
        save(p.parent, phase="ended", result="stopped in the setup", destroyed=gone)
        if m.job and m.job["shape"]:
            over(m.home, "stopped in the setup", gone)
        return 1 if gone else 3
    r = guard(api, ledger, p.parent, m, dog, row)
    del lock
    return verdict(r, m.home, m.small)


def name_shape(a):
    """For a run started with `--shape later`."""
    tmp = T.STATE / "split-shape.tmp"
    tmp.write_text(a.name)
    tmp.replace(T.STATE / "split-shape")
    print(f"The machine will train {a.name}: after the download, or within two minutes if it trains another shape now.")
    return 0


TIMER = r"""cd /root/trial && old=$(pgrep -f '^bash /root/trial/guard[-0-9]*[.]sh') && set -- $old || exit 3
new=/root/trial/guard-@NEW@.sh
sed -E 's/-lt [0-9]+ []]/-lt @NEW@ ]/' /root/trial/guard.sh > $new && grep -q -- '-lt @NEW@ ]' $new || exit 4
rm -f armed
( export $(tr '\0' '\n' < /proc/$1/environ | grep '^CONTAINER_'); nohup setsid bash $new > guard-new.log 2>&1 < /dev/null & )
for i in $(seq 40); do [ -s armed ] && break; sleep 1; done
[ -s armed ] && pgrep -f "^bash $new" > /dev/null || { pkill -f "^bash $new"; exit 5; }
kill $old; sleep 1; echo moved
# Vast's /.launch runs this file again at every start of the machine.
sed -i -E 's/-lt [0-9]+ []]/-lt @NEW@ ]/' /root/onstart.sh && grep -q -- '-lt @NEW@ ]' /root/onstart.sh && echo kept"""


def move_timer(shell, deadline):
    """The machine's own timer gets another time: the new one must run and reach Vast before the old one is stopped. The machine's
    start script gets it too, so that a pause does not bring the first timer back. Can be repeated at will."""
    rc, out = shell.run(TIMER.replace("@NEW@", str(int(deadline))), 100)
    if rc or "moved" not in out:
        raise T.Stop(f"the machine's timer was not moved ({rc}); the old one still counts")
    if "kept" not in out:
        T.say("WARNING: the machine's start script has the old time; if the machine is paused after it, it will destroy itself at its start")


def dogs(label):
    """Process numbers of the watchdogs here that guard this label."""
    r = subprocess.run(["pgrep", "-f", f"trial.py watchdog {re.escape(label)} "], capture_output=True, text=True)
    return [int(x) for x in r.stdout.split()]


def extend(a, make_shell=Shell, watchdog=T.start_watchdog, old_dogs=dogs, kill=os.kill):
    """More time for a training machine after a top-up. The script that watches it must have been stopped (kill -INT); this one takes over.
    The machine's own timer comes last, in `watch`, as soon as the machine runs and answers; until then the old time counts for the last copy too."""
    lock = alone() if a.go else None
    rows = training()
    if len(rows) != 1:
        raise T.Stop(f"{len(rows)} training machines, one expected")
    p, row = rows[0]
    api, ledger = connect_api(a.key_file), None
    shape = (row.get("job") or {}).get("shape")
    path, most = rel_money(shape) if is_rel(shape) else (T.STATE / "ledger-split.json", EXTENDED_CAP)
    if a.cap > most:
        raise T.Stop(f"${most:.2f} at most, not ${a.cap:.2f}")
    ledger = T.Ledger(path, a.cap, most)
    now, traffic = T.now(), row["traffic"]
    if a.bid:       # from now on another price; what is past stays at the old one, so it goes into the fixed part
        disk = row["price"] - float((api.instance(row["id"]) or {}).get("dph_base") or 0)
        if not 0 <= disk < 0.2 or a.bid + disk <= row["price"] or a.bid > price_cap(row["gpu"]):
            raise T.Stop(f"a bid of ${a.bid:.3f} is not above the present one, or above ${price_cap(row['gpu']):.2f}, or the machine does not tell its price")
        row = row | {"price": a.bid + disk, "traffic": traffic - (a.bid + disk - row["price"]) * (now - row["start"]) / 3600}
        print(f"Bid ${a.bid:.3f}, with the disk ${row['price']:.3f} an hour from now on.")
    others, credit, now = ledger.total() - ledger.rows[row["label"]], float(api.credit()), now
    by_cap = row["start"] + ((ledger.limit - others - row["traffic"]) / row["price"] * 60 - 5) * 60
    by_credit = now + ((credit - SPLIT_CREDIT - traffic) / row["price"] * 60 - 5) * 60       # all the traffic again: careful
    new = min(by_cap, by_credit, now + a.hours * 3600 if a.hours else 1e18)
    if new < row["deadline"] + 600:
        raise T.Stop(f"no more time to win: the cap allows {time.strftime('%H:%M', time.gmtime(by_cap))}, the credit of ${credit:.2f} {time.strftime('%H:%M', time.gmtime(by_credit))}, "
                     f"the deadline is {time.strftime('%H:%M', time.gmtime(row['deadline']))} UTC")
    worst = row["price"] * ((new - row["start"]) / 3600 + 5 / 60) + row["traffic"]
    print(f"Deadline from {time.strftime('%H:%M', time.gmtime(row['deadline']))} to {time.strftime('%H:%M', time.gmtime(new))} UTC; this machine then costs ${worst:.2f} at most, everything ${others + worst:.2f}. Credit ${credit:.2f}.")
    if not a.go:
        print("Nothing changed; --go does it.")
        return 0
    old = old_dogs(row["label"])
    ledger.set(row["label"], worst)
    if a.bid:
        api.call("PUT", f"/v0/instances/bid_price/{row['id']}/", {"client_id": "me", "price": a.bid})
        T.say(f"the bid is ${a.bid:.3f} now")
    dog = watchdog(row["label"], new + 60, a.key_file)
    first = row.get("first", row["deadline"])
    save(p.parent, price=row["price"], traffic=row["traffic"], deadline=new, first=first, box=row.get("box", row["deadline"]))
    for i in old:
        kill(i, signal.SIGTERM)
    T.say(f"deadline and watchdog are at {time.strftime('%H:%M', time.gmtime(new))} UTC now; the machine's own timer follows as soon as it answers")
    if lock:
        lock.close()
    return attach(a, make_shell, lambda *x: dog)


def end(a, make_shell=Shell, old_dogs=dogs, kill=os.kill):
    """Gives a training machine back: brings its newest checkpoint home if it runs at this moment, destroys it and books what it cost.
    The script that watches it must have been stopped first (kill -INT)."""
    lock = alone()
    rows = training()
    if len(rows) != 1:
        raise T.Stop(f"{len(rows)} training machines, one expected")
    p, row = rows[0]
    api, ledger = connect_api(a.key_file), ledger_for(False, split=True, shape=row["job"]["shape"])
    m = Machine(api, make_shell(p.parent), row["id"], T.now() + 1800, p.parent, {}, home=Path(row["home"]))
    m.job, m.sent = row["job"], row.get("sent", 0)
    launcher.use("desktop", m.job["shape"])
    before = at_home(m.home)
    T.set_signals()
    inst = api.instance(row["id"])
    if inst and inst.get("actual_status") == "running" and m.sh.connect(inst):
        T.say("it runs: the newest checkpoint home first")
        try:
            m.copy({}, True)
        except T.Interrupted:
            raise Left("stopped before anything was destroyed") from None
        except Exception as e:      # the checkpoint that is at home already stays
            T.say(f"PROBLEM: {type(e).__name__} {e}")
    else:
        T.say("it does not run: what is at home counts")
    guards = old_dogs(row["label"])
    dog = type("Dogs", (), {"terminate": lambda self: [kill(i, signal.SIGTERM) for i in guards]})()
    gone = finish(api, ledger, row["label"], m, dog, row["price"], row["traffic"], row["start"])
    save(p.parent, phase="ended", result="given back", destroyed=gone)
    over(m.home, "given back", gone)
    print(f"At home: {at_home(m.home) / 1e9:.1f} billion positions (before: {before / 1e9:.1f}). Spent, at most: ${ledger.total():.2f}. Machine {'destroyed' if gone else 'NOT CONFIRMED DESTROYED'}.")
    del lock
    return 0 if gone else 3


def cleanup(a):
    api = connect_api(a.key_file)
    found = api.labelled(PREFIX)
    for i in found:
        print(f"{i['id']} {i['label']}: {'destroyed' if api.destroy(int(i['id'])) else 'STILL THERE'}")
    left = len(api.labelled(PREFIX))
    print(f"{len(found)} machine(s) found; now {left}")
    return 3 if left else 0


def main(argv):
    p = argparse.ArgumentParser(prog="trial.py full", description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    s = {n: sub.add_parser(n) for n in ("run", "rehearse", "split", "extend", "end", "attach", "cleanup")}
    for x in s.values():
        x.add_argument("--key-file", type=Path, default=T.KEY)
    for n in ("run", "rehearse", "split"):
        s[n].add_argument("--cap", type=float, required=True, help="dollars for everything this mode rents, worst case included")
        s[n].add_argument("--rent", action="store_true", help="really rent and spend")
        s[n].add_argument("--gpu", action="append", help="only this card (may be repeated)")
    s["rehearse"].add_argument("--early", action="store_true", help="before the upload is complete: with three small files that are there already")
    x = s["extend"]
    x.add_argument("--cap", type=float, required=True, help="the new cap in dollars for everything `split` rented")
    x.add_argument("--bid", type=float, help="also raise the bid: dollars per hour without the disk")
    x.add_argument("--hours", type=float, help="from now, if less than the money allows")
    x.add_argument("--go", action="store_true", help="really move the deadline, then go on watching")
    x = s["split"]
    x.add_argument("--shape", choices=[n for n in launcher.SHAPES if n != "full"] + ["later"], required=True, help="later: named during the download with `trial.py full shape NAME`")
    sub.add_parser("shape").add_argument("name", choices=[n for n in launcher.SHAPES if n != "full" and not is_rel(n)])
    x.add_argument("--stages", choices=("main", "all"), default="all", help="end after the first stage, or go on as far as the money lasts (default)")
    x.add_argument("--on-demand", action="store_true", help="machines nobody can take away, at their full price")
    x.add_argument("--arm", action="store_true", help="first the 1/10-scale net with both changes, seed 1 (about 25 minutes)")
    x.add_argument("--machine", type=int, help="this Vast machine first; any other only if it is lost")
    x.add_argument("--lease-hours", type=float, help="take the named machine although its host offers it for only so many hours more (else 48); never less than our deadline and one hour")
    x.add_argument("--reserve", type=float, default=0.0, help="dollars of the credit that belong to something else")
    x.add_argument("--reliability", type=float, help="the least reliability of the machine named with --machine (default 0.98, as for all)")
    x.add_argument("--bid", type=float, help="dollars per hour without the disk, instead of the tool's own choice")
    x.add_argument("--queue", action="store_true", help="order also if the machine cannot start at once; it is destroyed if it does not run within 15 minutes")
    x.add_argument("--go-on", action="store_true", help="continue the run that is at home already")
    x.add_argument("--machines", type=int, default=5, help="orders one after another at most, if machines are lost or refused (default 5)")
    x.add_argument("--rehearse", action="store_true", help=f"a cheap machine, three small files, seven short epochs: at most ${SPLIT_REHEARSAL:.2f} of the same money")
    a = p.parse_args(argv)
    try:
        return {"run": lambda: order(a, False), "rehearse": lambda: order(a, True), "split": lambda: split(a), "shape": lambda: name_shape(a), "extend": lambda: extend(a), "end": lambda: end(a), "attach": lambda: attach(a), "cleanup": lambda: cleanup(a)}[a.cmd]()
    except Left as e:
        print(f"LEFT RUNNING. {e}", file=sys.stderr)
        return 5
    except (T.Stop, T.ApiError, T.Interrupted, r2.Fail, launcher.Stop) as e:
        print(f"stopped: {e}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
