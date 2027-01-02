#!/usr/bin/env python3
"""A $2 trial of rented GPUs for net training (README.md beside this file). Python standard library only.

  trial.py run               shows what would be rented and sent; rents nothing
  trial.py run --rent        the trial: one 4090, then one 5090 if the money allows
  trial.py reference         the same check on this machine's own GPU (about 3 minutes)
  trial.py cleanup           destroys every machine this script ever labelled
  trial.py report <folder>   prints the result of an earlier run again
  trial.py full ...          the full-size kb64-a run, with money limits of its own (full.py; `trial.py full --help`)

A machine is destroyed by four independent things: this script when it ends for any reason, a watchdog process on this
computer, a timer on the machine itself, and Vast when the credit is used up.
"""
import argparse
import fcntl
import hashlib
import json
import os
import re
import shlex
import signal
import statistics
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
STATE = Path(os.environ.get("RUSTDUCK_TRIAL_DIR", "~/agent-runs/vast-trial")).expanduser()
KEY = Path("~/.config/rustduck/vast.key").expanduser()
API = "https://console.vast.ai/api"
LABEL = "gpu-trial-"
IMAGE = "nvidia/cuda:12.8.1-base-ubuntu24.04"
LIMIT = 2.00                # dollars, all runs together; --limit can only lower it
ALSO = int(os.environ.get("VAST_ALSO") or 0)      # one named machine that Vast has not verified and that may have 12 threads (owner, 28 Dec)
DISK = 32                   # GB
TRAFFIC = (5.0, 0.5)        # GB down and up, generous: image, packages, compiler, sample; logs back
MAX_TRAFFIC_PRICE = 0.03    # $/GB
GPUS = {                    # highest price per hour with disk, and minutes until the machine is gone whatever happens
    "RTX 4090": (0.60, 50),
    "RTX 5090": (0.90, 48),
}


class Limits:
    """What a machine may be. TRIAL, the default everywhere, is the trial's; the full run (full.py) has its own."""

    def __init__(self, label=LABEL, disk=DISK, traffic=TRAFFIC, traffic_price=MAX_TRAFFIC_PRICE, reliability=0.98, inet_down=200, gpu_ram=0, bid=False):
        self.label, self.disk, self.traffic, self.traffic_price = label, disk, traffic, traffic_price
        self.reliability, self.inet_down, self.gpu_ram = reliability, inet_down, gpu_ram      # Mbit/s, MB
        self.machine = None     # only this one
        self.lease = None       # hours the offer must last, instead of the usual (full.py split --lease-hours, with a named machine)
        self.bid = bid          # interruptible machines, at a price we name (full.py split)

    def seconds(self, minutes):
        """How long the offer must last."""
        return 3600 * self.lease if self.lease else max(86400, 2 * 60 * minutes)


TRIAL = Limits()
FILES = ("NOTICE.txt", "check.bin", "init.bin", "sample.rfp", "speed.rfp", "src.tar")
LAYOUTS = ("kb16m-q4", "kb64-a")
# CPU against GPU on the desktop: at most 2 millionths in any loss, in six starts of real nets (8 batches).
TOL = (1, 1, 10, 10, 10)
MAIN, CONT, QAT = 8 * 8.54e9, 4 * 8.54e9, 3 * 2.14e9     # positions per stage (docs/archive/q4-full-run.md)
DESKTOP = {"main": 0.90e6, "h12": 11.6, "h32": 32.4}     # positions/s and hours on the GTX 1080 Ti
QAT_SLOWER = 0.95           # speed of the last stage against the second, on the desktop
FULL_GB = 128
BULLET_MINUTES = 12         # what the comparison with Bullet may need; with less left it is skipped

NUM = r"([0-9.]+)"
START = re.compile(rf"^start val loss {NUM} \(quantized {NUM}\)", re.M)
EPOCH = re.compile(rf"^epoch (\d+) lr \S+ train {NUM} val {NUM} \(quantized {NUM}\)", re.M)
RATE = re.compile(r", ([0-9.]+)M pos/s \(last ([0-9.]+) s\)")
PROF = re.compile(r"^prof (\d+) batches: gpu ([0-9.]+) ms/batch .*host prep ([0-9.]+) ms, host wait ([0-9.]+) ms; wall ([0-9.]+) ms", re.M)

now, sleep = time.time, time.sleep      # replaced in the tests


class Stop(Exception):
    """Ends the trial of a machine; it is destroyed on the way out."""


class Interrupted(Exception):
    """A signal: ends everything, not only one part."""


def say(text):
    print(time.strftime("%H:%M:%S ") + text, flush=True)


# ---------------------------------------------------------------- Vast

class ApiError(Exception):
    def __init__(self, code, text):
        super().__init__(f"HTTP {code}: {text}")
        self.code = code


class Api:
    def __init__(self, key, base=API):
        self.key, self.base = key, base

    def call(self, method, path, body=None, tries=5):
        """One request. Repeats only what is safe to repeat: the caller sets tries=1 for renting."""
        for i in range(tries):
            req = urllib.request.Request(self.base + path, method=method, data=None if body is None else json.dumps(body).encode(),
                                         headers={"Authorization": f"Bearer {self.key}", "Content-Type": "application/json",
                                                  "Accept": "application/json", "User-Agent": "gpu-trial/1"})
            try:
                with urllib.request.urlopen(req, timeout=30) as r:
                    out = json.loads(r.read().decode() or "{}")
                if isinstance(out, dict) and out.get("success") is False:
                    raise ApiError(200, str(out.get("msg") or out.get("error"))[:300])
                return out
            except urllib.error.HTTPError as e:
                err = ApiError(e.code, e.read().decode(errors="replace")[:300])
                if e.code != 429 and e.code < 500:
                    raise err from None
            except (OSError, ValueError) as e:
                err = ApiError(0, f"{type(e).__name__}: {e}")
            if i + 1 < tries:
                sleep(3 * 2 ** i)
        raise err

    def credit(self):
        u = self.call("GET", "/v0/users/current/")
        return u.get("credit", u.get("balance"))

    def offers(self, gpu, cap, minutes, lim=TRIAL):
        body = {"limit": 100, "order": [["dph_total", "asc"]], "allocated_storage": lim.disk,
                **({} if ALSO and lim.machine == ALSO else {"verified": {"eq": True}}), "rentable": {"eq": True}, "rented": {"eq": False}, "num_gpus": {"eq": 1},
                "gpu_name": {"in": [gpu, gpu.replace(" ", "_")]}, "dph_total": {"lte": cap}, "disk_space": {"gte": lim.disk},
                "reliability": {"gte": lim.reliability}, "cuda_max_good": {"gte": 12.8}, "direct_port_count": {"gte": 1},
                "duration": {"gte": lim.seconds(minutes)}} | ({"type": "bid"} if lim.bid else {}) | ({"machine_id": {"eq": lim.machine}} if lim.machine else {})
        if lim.bid:     # Vast compares this field with the on-demand price, also in a search for bids; `suitable` below checks ours
            del body["dph_total"]
        found = self.call("POST", "/v0/bundles/", body).get("offers") or []
        if lim.bid:
            found = [at_bid(o, 1.1 * float(o["min_bid"]), lim) for o in found if float(o.get("min_bid") or 0) > 0]
        # The filters again, on what came back: a field Vast ignores must not rent the wrong machine.
        good = [o for o in found if suitable(o, gpu, cap, minutes, lim)]
        return sorted(good, key=lambda o: (hourly(o, lim), -o.get("reliability", 0)))

    def instance(self, iid):
        """The machine's record, or None if it no longer exists."""
        try:
            out = self.call("GET", f"/v0/instances/{iid}/")
        except ApiError as e:
            if e.code == 404:
                return None
            raise
        return out.get("instances", out) or None

    def labelled(self, prefix):
        out = self.call("GET", "/v1/instances/").get("instances") or []
        return [i for i in out if str(i.get("label") or "").startswith(prefix)]

    def destroy(self, iid):
        """True once the machine is confirmed gone."""
        for i in range(8):
            for path in (f"/v0/instances/{iid}/", f"/v0/instances/{iid}"):
                try:
                    self.call("DELETE", path, {}, tries=2)
                    break
                except ApiError as e:
                    if e.code != 404:
                        say(f"destroying {iid}: {e}")
            sleep(3)
            try:
                if self.instance(iid) is None:
                    return True
            except ApiError as e:
                say(f"checking {iid}: {e}")
            sleep(5 * (i + 1))
        return False


def hourly(o, lim=TRIAL):
    """Price per hour with our disk, whichever way of counting is dearer."""
    return max(float(o["dph_total"]), float(o.get("dph_base") or 0) + float(o.get("storage_cost") or 0) * lim.disk / 730)


def at_bid(o, dollars, lim):
    """An interruptible offer at our own bid per hour. The disk comes on top."""
    bid = round(max(dollars, float(o["min_bid"]) + 0.005), 3)
    return o | {"bid": bid, "dph_base": bid, "dph_total": bid + float(o.get("storage_cost") or 0) * lim.disk / 730}


def worst(o, minutes, lim=TRIAL):
    """Dollars if everything goes wrong: the full time plus 5 minutes for the last safeguards, and all the traffic."""
    return hourly(o, lim) * (minutes + 5) / 60 + traffic(o, lim)


def traffic(o, lim=TRIAL):
    return lim.traffic[0] * float(o.get("inet_down_cost") or 0) + lim.traffic[1] * float(o.get("inet_up_cost") or 0)


def suitable(o, gpu, cap, minutes, lim=TRIAL):
    return (lim.machine in (None, o.get("machine_id")) and str(o.get("gpu_name", "")).replace("_", " ") == gpu and o.get("num_gpus") == 1 and hourly(o, lim) <= cap
            and (o.get("verification") == "verified" or ALSO and o.get("machine_id") == ALSO) and o.get("rentable") is not False and not o.get("rented") and not o.get("is_bid")
            and float(o.get("cuda_max_good") or 0) >= 12.8 and float(o.get("reliability") or o.get("reliability2") or 0) >= lim.reliability
            and float(o.get("cpu_cores_effective") or 0) >= 12 and float(o.get("disk_bw") or 0) >= 500 and float(o.get("cpu_ram") or 0) >= 24000
            and float(o.get("inet_down") or 0) >= lim.inet_down and max(float(o.get("inet_down_cost") or 0), float(o.get("inet_up_cost") or 0)) <= lim.traffic_price
            and float(o.get("duration") or 0) >= lim.seconds(minutes) and float(o.get("gpu_ram") or 0) >= lim.gpu_ram
            # From China the machine cannot reach Vast, so its own timer never arms (23 December, first 4090).
            and not str(o.get("geolocation") or "").strip().endswith("CN"))


# ---------------------------------------------------------------- the machine

def onstart(pubkey, deadline):
    """Runs at every start of the machine: lets us in, and destroys the machine at `deadline` whatever happens here."""
    return f"""mkdir -p /root/.ssh /root/trial/out; touch /root/.no_auto_tmux
grep -qF '{pubkey}' /root/.ssh/authorized_keys 2>/dev/null || echo '{pubkey}' >> /root/.ssh/authorized_keys
chmod 700 /root/.ssh; chmod 600 /root/.ssh/authorized_keys
cat > /root/trial/guard.sh <<'GUARD'
rm -f /root/trial/armed
call() {{ curl -sS -m 20 -o /dev/null -w '%{{http_code}}' -X $1 -H "Authorization: Bearer $CONTAINER_API_KEY" https://console.vast.ai/api/v0/instances/$CONTAINER_ID/; }}
left() {{ [ $(date +%s) -lt {int(deadline)} ] && [ ! -e /root/trial/destroy-now ]; }}
until command -v curl; do apt-get update -qq; apt-get install -y -qq curl ca-certificates; sleep 2; done
while left; do
  if [ ! -e /root/trial/armed ] && [ "$(call GET)" = 200 ]; then date +%s > /root/trial/armed; fi
  sleep 5
done
while :; do call DELETE; sleep 15; done
GUARD
DEBIAN_FRONTEND=noninteractive nohup setsid bash /root/trial/guard.sh > /root/trial/guard.log 2>&1 < /dev/null &
"""


class Ssh:
    """Commands and files over ssh, with a key made for this run only."""

    def __init__(self, folder):
        self.key, self.known, self.at = folder / "ssh-key", folder / "known_hosts", None
        subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", "trial", "-f", str(self.key)], check=True)
        self.pubkey = self.key.with_suffix(".pub").read_text().strip()

    def cmd(self, at, command):
        return ["ssh", "-T", "-i", str(self.key), "-p", str(at[1]), "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10",
                "-o", "ServerAliveInterval=10", "-o", "ServerAliveCountMax=3", "-o", "StrictHostKeyChecking=accept-new", "-o", "LogLevel=ERROR",
                "-o", f"UserKnownHostsFile={self.known}", "-o", "ForwardAgent=no", f"root@{at[0]}", command]

    def connect(self, inst):
        """Finds a way in: directly, else through Vast's relay."""
        port = ((inst.get("ports") or {}).get("22/tcp") or [{}])[0].get("HostPort")
        ways = [(inst.get("public_ipaddr"), port), (inst.get("ssh_host"), inst.get("ssh_port"))]
        self.known.unlink(missing_ok=True)
        for host, p in ways:
            if host and p:
                self.at = (str(host).strip(), int(p))
                if self.run("true", 20)[0] == 0:
                    return True
        self.at = None
        return False

    def run(self, command, timeout=60):
        try:
            r = subprocess.run(self.cmd(self.at, command), stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout)
            return r.returncode, r.stdout.decode(errors="replace")
        except subprocess.TimeoutExpired:
            return 255, ""

    def put(self, folder, names, timeout):
        tar = subprocess.Popen(["tar", "-C", str(folder), "--owner=0", "--group=0", "--numeric-owner", "-cf", "-", *names], stdout=subprocess.PIPE)
        try:
            r = subprocess.run(self.cmd(self.at, "tar xf - -C /root/trial"), stdin=tar.stdout, capture_output=True, timeout=timeout)
            return tar.wait(10) == 0 and r.returncode == 0
        except subprocess.TimeoutExpired:
            return False
        finally:
            tar.kill()


def trainer(layout, *more, half=True, exe="./nnue-trainer-cuda", factorise=True, prof=False, data="sample.rfp", skip=4):
    env = ["env", "NNUE_CUDA_HEAD_CH=1024", "NNUE_PROGRESS_SECS=5"] + (["NNUE_CUDA_PROF=1"] if prof else [])
    return [*env, exe, "train", "--data", data, "--val", "check.bin", *([] if data == "pool.bin" else ["--stream-stride", "4"]), "--hidden", "1536", "--buckets", "8",
            "--head", "pairwise", "--batch", "16384", "--wdl-skip", str(skip), "--lambda", "0.5", "--seed", "1", "--lr", "2e-4", "--lr-end", "1e-6",
            "--king-buckets", layout, *(["--factorise"] if factorise else []), *(["--half"] if half else []), *map(str, more)]


def check_args(layout, batches, name):
    return ["--init", "init.bin", "--epochs", 1, "--epoch-size", 64 * 16384, "--shuffle-buffer", 1 << 20, "--threads", 2, "--loader-threads", 0,
            "--max-batches", batches, "--checkpoint", "/dev/null", "--out", f"out/{name}.bin"]


def losses(text):
    s, e = START.findall(text), EPOCH.findall(text)
    if len(s) != 1 or not e:
        raise Stop("no loss lines in the trainer's log")
    return [float(x) for x in s[0]] + [float(x) for x in e[-1][1:]]


def agree(got, want, tol):
    """Differences in millionths, and whether all are within the tolerance."""
    d = [round((a - b) * 1e6) for a, b in zip(got, want, strict=True)]
    return d, all(abs(x) <= t for x, t in zip(d, tol))


def speed(text):
    """Positions per second over the steady part of a run: (mean, half-width of the 95% interval, seconds)."""
    rows = [(float(r) * 1e6, float(s)) for r, s in RATE.findall(text)][4:]      # the first includes filling the shuffle buffer; 15 s more to warm up
    if len(rows) < 4:
        raise Stop(f"only {len(rows)} steady speed readings")
    r = [x for x, _ in rows]
    return statistics.mean(r), 2.3 * statistics.stdev(r) / len(r) ** 0.5, sum(s for _, s in rows)


def gpu_log(text):
    """Medians over the busy seconds of a step."""
    names = ("busy", "memory_busy", "clock", "memory_clock", "watts", "watt_limit", "celsius", "memory_mb")
    rows = [x.split(",") for x in text.splitlines()]
    rows = [[float(y) for y in x] for x in rows if len(x) == len(names) and all(re.fullmatch(r"\s*[0-9.]+\s*", y) for y in x)]
    busy = [x for x in rows if x[0] >= 20] or rows
    return {n: statistics.median(x[i] for x in busy) for i, n in enumerate(names)} if busy else {}


def prof(text):
    m = PROF.findall(text)
    if not m:
        raise Stop("no profile line")
    return dict(zip(("batches", "gpu", "prep", "wait", "wall"), map(float, m[-1])))


class Machine:
    """One rented machine from the first check to its end."""

    def __init__(self, api, shell, inst_id, deadline, folder, reference, minutes_left=None):
        self.api, self.sh, self.id, self.deadline, self.folder, self.ref = api, shell, inst_id, deadline, folder, reference
        self.res = {"steps": {}, "problems": []}

    def left(self):
        return self.deadline - now()

    def need_time(self, seconds, what):
        if self.left() < seconds + 60:
            raise Stop(f"no time left for {what}")

    def wait_up(self, limit, since=0):
        """Until the machine runs, lets us in and its own timer works (set after `since`)."""
        end = min(now() + limit, self.deadline)
        missing, shown = 0, None
        while now() < end:
            try:
                inst = self.api.instance(self.id)
            except ApiError as e:
                say(f"asking for the machine: {e}")
                sleep(5)
                continue
            if inst is None:
                missing += 1
                if missing > 5:
                    raise Stop("the machine disappeared")
                sleep(5)
                continue
            missing, st = 0, inst.get("actual_status")
            if st != shown:
                say(f"machine {self.id}: {st}")
                shown = st
            if st == "running" and self.sh.connect(inst):
                rc, out = self.sh.run("cat /root/trial/armed && date +%s")
                if rc == 0 and len(out.split()) == 2 and int(out.split()[0]) > since - 60:
                    if abs(int(out.split()[1]) - now()) > 300:
                        raise Stop("the machine's clock is wrong, so its timer is too")
                    return inst
            sleep(5)
        raise Stop(f"the machine was not usable after {limit} s (last status {shown}; reachable: {bool(self.sh.at)}; its timer must work)")

    def step(self, name, command, limit):
        """Runs one step in the background on the machine, so a dropped connection does not end it. Returns its log."""
        self.need_time(min(limit, 60), name)
        say(name)
        rc, out = self.sh.run(f"cd /root/trial && bash remote.sh start {name} {shlex.join(map(str, command))}")
        if rc:
            raise Stop(f"{name} did not start: {out[-200:]}")
        end, code = min(now() + limit, self.deadline - 45), None
        while now() < end and code is None:
            sleep(3)
            rc, out = self.sh.run(f"cat /root/trial/out/{name}.rc")
            code = out.strip() if rc == 0 and out.strip() else None
        texts = {}
        for ext in ("log", "time", "gpu", "load"):
            rc, texts[ext] = self.sh.run(f"cat /root/trial/out/{name}.{ext}")
            (self.folder / f"{name}.{ext}").write_text(texts[ext] if rc == 0 else "")
        t = texts["time"].split()[-3:]
        self.res["steps"][name] = {"rc": code, "real_user_sys": [float(x) for x in t] if len(t) == 3 else None}
        if code is None:
            self.sh.run(f"kill -9 -- -$(cat /root/trial/out/{name}.pid)")       # must not disturb the next step
        if code != "0":
            raise Stop(f"{name} " + ("ran too long" if code is None else f"failed ({code})") + f": {texts['log'][-300:]}")
        return texts["log"]

    def attempt(self, what, f, *a):
        """Runs a part of the trial; a failure is noted and the next part still runs."""
        try:
            f(*a)
        except Interrupted:
            raise
        except Exception as e:      # a slip in one part must not cost the others
            say(f"PROBLEM in {what}: {type(e).__name__} {e}")
            self.res["problems"].append(f"{what}: {type(e).__name__} {e}")

    # -------- the parts

    def setup(self, payload, manifest):
        say("sending the files")
        t = now()
        if not self.sh.put(payload, FILES, min(900, self.left() - 60)):
            raise Stop("sending the files failed")
        self.res["upload_seconds"] = round(now() - t)
        rc, _ = self.sh.run("cd /root/trial && tar xOf src.tar scripts/vast_trial/remote.sh > remote.sh && rm -f out/*.rc")
        if rc:
            raise Stop("unpacking failed")
        log = self.step("build", ["bash", "remote.sh", "build"], 900)
        for name, f in manifest["files"].items():
            if name != "NOTICE.txt" and f"{f['sha256']}  {name}" not in log:
                raise Stop(f"{name} arrived damaged")
        rc, out = self.sh.run("nvidia-smi --query-gpu=name,driver_version,power.limit,memory.total --format=csv,noheader; nvidia-smi | grep -o 'CUDA Version: [0-9.]*';"
                              " nproc; lscpu | grep 'Model name'; free -g | grep Mem")
        self.res["machine"] = out.strip().splitlines()

    def check(self):
        self.res["check"] = {}
        for layout in LAYOUTS:
            for n in (8, 64):
                name = f"check-{layout}-{n}"
                got = losses(self.step(name, trainer(layout, *check_args(layout, n, name)), 240))
                _, h = self.sh.run(f"cd /root/trial/out && sha256sum {name}.bin | cut -c1-64; rm -f {name}.*bin")
                row = {"losses": got, "net": h.strip()}
                for who, ref in self.ref.items():
                    want = ref["checks"][name]
                    d, ok = agree(got, want["losses"], TOL)
                    row[who] = {"millionths": d, "ok": ok, "same_bytes": bool(want.get("net")) and want["net"] == h.strip()}
                self.res["check"][name] = row
                say(f"{name}: " + ", ".join(f"{w} {'agrees' if row[w]['ok'] else 'DISAGREES'} {row[w]['millionths']}" for w in self.ref))

    def speeds(self, cores):
        """`fast` gives the data side more threads; the nets do not depend on the number of threads."""
        fast = ["--threads", 4, "--loader-threads", max(2, min(8, int(cores) - 4))]
        slow = ["--threads", 2, "--loader-threads", 0]          # as on the desktop

        def run(name, layout, threads, batches, data="speed.rfp", **kw):
            args = ["--init", "init.bin", "--epochs", 4, "--epoch-size", 1707750000, *threads, "--max-batches", batches,
                    *([] if data == "pool.bin" else ["--shuffle-buffer", 1 << 26]), "--checkpoint", "/dev/null", "--out", f"out/{name}.bin"]
            log = self.step(name, trainer(layout, *args, data=data, **kw), 480)
            self.sh.run(f"rm -f /root/trial/out/{name}.*bin")
            return log

        def batches(seconds):
            return max(2000, min(90000, round(seconds * 1000 / p["wall"])))

        s = self.res["speed"] = {}
        self.step("pool", ["bash", "remote.sh", "pool"], 240)
        p = self.res["profile"] = prof(run("profile", LAYOUTS[0], fast, 1500, prof=True))
        self.res["profile_memory"] = prof(run("profile-memory", LAYOUTS[0], fast, 1500, "pool.bin", prof=True))
        for name, layout, threads, secs, data, kw in (
                ("q4-main", LAYOUTS[0], fast, 200, "speed.rfp", {}), ("q4-main-from-memory", LAYOUTS[0], fast, 80, "pool.bin", {}),
                ("a-main", LAYOUTS[1], fast, 120, "speed.rfp", {}), ("q4-second-stage", LAYOUTS[0], fast, 80, "speed.rfp", {"factorise": False}),
                ("q4-main-desktop-threads", LAYOUTS[0], slow, 60, "speed.rfp", {})):
            log = run(name, layout, threads, batches(secs), data, **kw)
            r, ci, sec = speed(log)
            t = self.res["steps"][name]["real_user_sys"]
            s[name] = {"rate": r, "ci": ci, "seconds": sec, "cores": (t[1] + t[2]) / t[0] if t else None, **gpu_log((self.folder / f"{name}.gpu").read_text())}
            say(f"{name}: {r / 1e6:.2f}M positions/s +- {ci / 1e6:.2f}")

    def feeds(self):
        m = re.search(r"([0-9.]+) ([GM])B/s", self.step("disk", ["bash", "remote.sh", "disk"], 180))
        self.res["disk_mb_s"] = float(m[1]) * (1000 if m[2] == "G" else 1) if m else None
        m = re.search(r"download ([0-9.]+)", self.step("net", ["bash", "remote.sh", "net"], 90))
        self.res["net_mb_s"] = float(m[1]) / 1e6 if m else None

    def resume(self):
        """Two epochs, stop the machine, start it, two more; against four in one go."""
        out = self.res["resume"] = {}
        base = ["--epochs", 4, "--epoch-size", 500 * 16384, "--shuffle-buffer", 1 << 22, "--threads", 4, "--loader-threads", 4]

        def go(name, *more):
            log = self.step(name, trainer(LAYOUTS[1], *base, *more, "--out", f"out/{name}.bin"), 300)
            return log, [[float(x) for x in e[1:]] for e in EPOCH.findall(log)]

        _, whole = go("resume-whole", "--init", "init.bin", "--checkpoint", "/dev/null")
        _, first = go("resume-first", "--init", "init.bin", "--checkpoint", "out/run.ckpt", "--max-batches", 1000)
        sha = "cd /root/trial/out && sync && sha256sum run.ckpt | cut -c1-64"
        before = self.sh.run(sha, 120)[1].strip()
        self.need_time(420, "stopping and starting")
        say("stopping the machine")
        t = now()
        self.api.call("PUT", f"/v0/instances/{self.id}/", {"state": "stopped"})
        while now() - t < 180 and (self.api.instance(self.id) or {}).get("actual_status") == "running":
            sleep(5)
        out["stop_seconds"] = round(now() - t)
        say("starting it again")
        t = now()
        self.api.call("PUT", f"/v0/instances/{self.id}/", {"state": "running"})
        try:
            self.wait_up(300, since=t)
        except Stop as e:
            out["verdict"] = "the machine did not come back; its GPU may have been rented to someone else"
            raise Stop(f"{out['verdict']} ({e})") from None
        out["start_seconds"] = round(now() - t)
        out["same_checkpoint"] = len(before) == 64 and self.sh.run(sha, 120)[1].strip() == before
        log, second = go("resume-second", "--resume", "out/run.ckpt", "--checkpoint", "/dev/null")
        start = [float(x) for x in START.findall(log)[0]]
        out["start_equals_end"] = agree(start, first[-1][1:], (1, 1))
        out["final_against_whole_run"] = round((second[-1][1] - whole[-1][1]) * 1e6)
        out["epoch_losses"] = {"whole": whole, "first": first, "second": second}
        ok = out["same_checkpoint"] and out["start_equals_end"][1] and abs(out["final_against_whole_run"]) <= 200
        out["verdict"] = "resumes" if ok else "DOES NOT RESUME CLEANLY"
        say(f"stop and start: {out['verdict']}")

    def bullet(self):
        """Our trainer against Bullet: same shape, same ready records from memory, no positions skipped. Speed only."""
        if self.left() < 60 * BULLET_MINUTES:
            self.res["bullet"] = {"skipped": f"only {self.left() / 60:.0f} minutes were left"}
            say("Bullet skipped: " + self.res["bullet"]["skipped"])
            return
        out = self.res["bullet"] = {}
        out["version"] = re.findall(r"bullet[^#\s]*#([0-9a-f]{40})", self.step("bullet-build", ["bash", "remote.sh", "bullet"], 360))[:1]
        wall = (self.res.get("profile_memory") or {}).get("wall") or 5
        # Ours first; Bullet with and without the shared (factoriser) block, which its example adds in a different way.
        for name, half in (("ours-half", True), ("ours-f32", False)):
            args = ["--init", "init.bin", "--epochs", 4, "--epoch-size", 1707750000, "--threads", 4, "--loader-threads", 0,
                    "--max-batches", max(2000, min(40000, round(55000 / wall))), "--checkpoint", "/dev/null", "--out", f"out/{name}.bin"]
            log = self.step(name, trainer(LAYOUTS[0], *args, half=half, data="pool.bin", skip=0), 240)
            self.sh.run(f"rm -f /root/trial/out/{name}.*bin")
            out[name] = {"rate": speed(log)[0], **gpu_log((self.folder / f"{name}.gpu").read_text())}
        for name, factoriser in (("bullet-f32", 1), ("bullet-f32-no-factoriser", 0)):
            log = self.step(name, ["env", "LD_LIBRARY_PATH=/usr/local/cuda/lib64", "./bullet-bench", "pool.bin", 25, 40, factoriser], 150)
            rows = re.findall(r"^bullet ([0-9.]+)M pos/s over", log, re.M)
            if "bullet-bench: done" not in log or not rows:
                raise Stop(f"{name} gave no speed")
            out[name] = {"rate": float(rows[-1]) * 1e6, **gpu_log((self.folder / f"{name}.gpu").read_text())}
        for name in ("ours-half", "ours-f32", "bullet-f32", "bullet-f32-no-factoriser"):
            say(f"{name}: {out[name]['rate'] / 1e6:.2f}M positions/s")

    def end_itself(self):
        """The machine's own way to destroy itself, tried for real."""
        self.sh.run("touch /root/trial/destroy-now")
        for _ in range(12):
            sleep(5)
            if self.api.instance(self.id) is None:
                self.res["destroyed_itself"] = True
                return
        self.res["destroyed_itself"] = False
        raise Stop("the machine did not destroy itself; doing it from here")


# ---------------------------------------------------------------- money

class Ledger:
    """What all runs together may have cost. A machine counts with its worst case until it is known to be gone."""

    def __init__(self, path, limit, top=LIMIT):
        self.path, self.limit = path, min(limit, top)
        self.rows = json.loads(path.read_text()) if path.exists() else {}

    def total(self):
        return sum(self.rows.values())

    def reserve(self, label, dollars):
        if self.total() + dollars > self.limit:
            raise Stop(f"${dollars:.2f} at worst on top of ${self.total():.2f} is over the limit of ${self.limit:.2f}")
        self.set(label, dollars)

    def set(self, label, dollars):
        self.rows[label] = round(dollars, 4)
        tmp = self.path.with_suffix(".tmp")
        tmp.write_text(json.dumps(self.rows, indent=1))
        tmp.replace(self.path)


def rent(api, offer, label, pubkey, deadline, lim=TRIAL):
    """The machine's number. If the answer to the order is lost, the machine is looked for by its label."""
    body = {"image": IMAGE, "disk": lim.disk, "label": label, "runtype": "ssh_direct", "target_state": "running", "cancel_unavail": True,
            "onstart": onstart(pubkey, deadline)} | ({"price": offer["bid"]} if lim.bid else {})
    if offer.get("queue"):      # Vast's own default for bids: accept the order also if the machine cannot start at once; `wait_up` ends the waiting
        del body["cancel_unavail"]
    try:
        return int(api.call("PUT", f"/v0/asks/{offer['id']}/", body, tries=1)["new_contract"])
    except (ApiError, KeyError, TypeError, ValueError) as e:
        if isinstance(e, ApiError) and 400 <= e.code < 500:
            raise Stop(f"renting refused: {e}") from None
        say(f"no clear answer to the order ({e}); looking for the machine")
        for _ in range(6):
            sleep(10)
            found = api.labelled(label)
            if found:
                return int(found[0]["id"])
        raise Stop("the order failed") from None


def start_watchdog(label, at, key_file):
    return subprocess.Popen([sys.executable, str(Path(__file__).resolve()), "watchdog", label, str(int(at)), "--key-file", str(key_file)],
                            start_new_session=True, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def use(api, offer, gpu, minutes, ledger, folder, payload, manifest, reference, make_shell=Ssh, watchdog=start_watchdog, key_file=KEY):
    """Rents one machine, runs the trial on it and destroys it."""
    folder.mkdir(parents=True)
    label = f"{LABEL}{int(now())}-{gpu[-4:]}"
    shell = make_shell(folder)
    ledger.reserve(label, worst(offer, minutes))
    t0 = now()
    deadline = t0 + 60 * minutes
    m = Machine(api, shell, None, deadline, folder, reference)
    m.res.update(gpu=gpu, price=hourly(offer), offer={k: offer.get(k) for k in (
        "cpu_name", "cpu_cores_effective", "cpu_ram", "reliability", "inet_down", "inet_up", "inet_down_cost", "inet_up_cost", "storage_cost",
        "driver_version", "cuda_max_good", "disk_bw", "pcie_bw", "geolocation")})
    dog, gone, interrupted = watchdog(label, deadline + 60, key_file), False, False
    try:
        m.id = rent(api, offer, label, shell.pubkey, deadline)
        say(f"rented {gpu} at ${hourly(offer):.2f}/h: machine {m.id}")
        m.wait_up(600)
        m.res["ready_seconds"] = round(now() - t0)
        m.setup(payload, manifest)
        m.attempt("the check", m.check)
        m.attempt("the speeds", m.speeds, offer["cpu_cores_effective"])
        m.attempt("disk and network", m.feeds)
        m.attempt("stop and start", m.resume)
        m.attempt("the comparison with Bullet", m.bullet)
        m.attempt("self-destruction", m.end_itself)
    except (Stop, ApiError, Interrupted) as e:
        say(f"PROBLEM: {e}")
        interrupted = isinstance(e, Interrupted)
        m.res["problems"].append(str(e))
    finally:
        for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):    # nothing may interrupt this part
            signal.signal(s, signal.SIG_IGN)
        ids = {m.id} if m.id else set()
        try:
            ids |= {int(i["id"]) for i in api.labelled(label)}
            gone = True
        except ApiError as e:
            say(f"listing the machines: {e}")
        for i in ids:
            gone = api.destroy(i) and (gone or i == m.id)
        hours = (now() - t0) / 3600
        if gone:
            ledger.set(label, hourly(offer) * hours + traffic(offer))
            if m.id:        # after an order without a clear answer it stays on guard
                dog.terminate()
            say(f"machine destroyed after {hours * 60:.0f} minutes, at most ${ledger.rows[label]:.2f}")
        else:
            say(f"NOT CONFIRMED DESTROYED: {ids or label}. Look at https://cloud.vast.ai/instances/ NOW. The timers go on trying.")
        m.res.update(destroyed=gone, minutes=hours * 60, cost_at_most=ledger.rows[label])
        (folder / "result.json").write_text(json.dumps(m.res, indent=1))
        set_signals()
    if interrupted:
        raise Interrupted("stopped by a signal; the machine was dealt with above")
    return m.res


# ---------------------------------------------------------------- the answers

def forecast(res, prices):
    """Hours and dollars for the two full-size runs, as (low, middle, high)."""
    s = res.get("speed", {})
    if "q4-main" not in s or "q4-second-stage" not in s:
        return None
    main, second = s["q4-main"], s["q4-second-stage"]
    h_second = (CONT + QAT / QAT_SLOWER) / second["rate"] / 3600
    h_main = MAIN / main["rate"] / 3600
    rel = max(main["ci"] / main["rate"], second["ci"] / second["rate"])
    # 10%: another machine of the same kind, heat after hours, epoch ends. A judgement; the trial cannot measure it.
    f = 1 + (rel ** 2 + 0.10 ** 2) ** 0.5
    out = {}
    for name, h in (("12-hour route", h_second), ("32-hour route", h_second + h_main)):
        hours = (h / f, h, h * f)
        out[name] = {"hours": hours, "dollars": tuple(x * p for x, p in zip(hours, prices))}
    return out


def limit(res):
    """What holds the speed back: training from memory against the real loader, and who waits for whom in a batch."""
    s, p, q = res.get("speed", {}), res.get("profile"), res.get("profile_memory")
    if not p or not q or "q4-main" not in s or "q4-main-from-memory" not in s:
        return "not measured"
    data = s["q4-main-from-memory"]["rate"] / s["q4-main"]["rate"] - 1
    # From memory nothing is unpacked, so the rest is GPU against preparing the batch; the CPU waits if the GPU is the slower one.
    rest = "the GPU" if q["wait"] > 0.1 * q["wall"] else "the CPU preparing batches"
    text = f"reading and unpacking the data, then {rest}" if data > 0.03 else rest
    text += f"; batches from memory are {100 * data:+.1f}% faster"
    for name, x in (("real data", p), ("from memory", q)):
        text += (f"; {name}, per batch: {x['wall']:.2f} ms, of which CPU preparing {x['prep']:.2f}, CPU waiting for the GPU {x['wait']:.2f}, "
                 f"waiting for data and other {max(0, x['wall'] - x['prep'] - x['wait']):.2f}")
    if "q4-main-desktop-threads" in s:
        text += f"; the desktop's thread settings are {100 * (s['q4-main-desktop-threads']['rate'] / s['q4-main']['rate'] - 1):+.0f}%"
    if res.get("disk_mb_s"):
        need = s["q4-main"]["rate"] / 0.88 * 4 * FULL_GB / 21200
        text += f"; the full data needs {need:.0f} MB/s from disk, the disk gave {res['disk_mb_s']:.0f}" + (" (TOO SLOW)" if res["disk_mb_s"] < need else "")
    return text


def bullet_lines(res):
    b = res.get("bullet")
    if not b or "skipped" in b:
        return [f"5. Bullet: {b['skipped'] if b else 'not done'}"]
    out = [f"5. Against Bullet {(b.get('version') or ['?'])[0][:12]} (unmodified; H1536, 64 blocks as kb16m-q4, 8 output buckets, pairwise head, batch 16384, records from memory):"]
    names = [n for n in ("ours-half", "ours-f32", "bullet-f32", "bullet-f32-no-factoriser") if n in b]
    for n in names:
        x = b[n]
        out.append(f"   {n}: {x['rate'] / 1e6:.2f}M positions/s, GPU busy {x.get('busy', 0):.0f}%, {x.get('watts', 0):.0f} W, memory at {x.get('memory_clock', 0):.0f} MHz")
    if "ours-f32" in b and "bullet-f32" in b:
        same, best = b["ours-f32"]["rate"] / b["bullet-f32"]["rate"], b["ours-half"]["rate"] / b["bullet-f32"]["rate"]
        out.append(f"   Ours is {same:.2f} times Bullet at full precision, {best:.2f} times with our half precision; Bullet documents no half-precision option. "
                   "On the GTX 1080 Ti: 2.9 and 3.2 times (23 December)")
        if best < 0.95:
            out.append(f"   OURS IS SLOWER on this card. What limits ours: {limit(res)}")
    return out


def report(results):
    out = []
    for r in results:
        out.append(f"\n== {r['gpu']} at ${r['price']:.2f}/h: {r['minutes']:.0f} minutes, at most ${r['cost_at_most']:.2f}; destroyed: {'yes' if r['destroyed'] else 'NOT CONFIRMED'}")
        out += [f"  {x}" for x in r.get("machine", [])]
        c = r.get("check", {})
        whos = sorted({w for row in c.values() for w in row if w not in ("losses", "net")})
        for w in whos:
            ok = len(c) == 4 and all(row[w]["ok"] for row in c.values())
            same = sum(row[w]["same_bytes"] for row in c.values())
            out.append(f"1. Agrees with {w}: {'YES' if ok else 'NO or incomplete'} ({same} of {len(c)} nets byte-identical); "
                       "differences in millionths " + "; ".join(str(row[w]["millionths"]) for row in c.values()))
        if not c:
            out.append("1. Check: not done")
        for n, s in r.get("speed", {}).items():
            out.append(f"2. {n}: {s['rate'] / 1e6:.2f}M positions/s +- {s['ci'] / 1e6:.2f} over {s['seconds']:.0f} s, {s['rate'] / DESKTOP['main']:.1f} times the 1080 Ti"
                       f" (GPU busy {s.get('busy', 0):.0f}%, {s.get('watts', 0):.0f} of {s.get('watt_limit', 0):.0f} W, memory at {s.get('memory_clock', 0):.0f} MHz, "
                       f"{s['cores'] or 0:.1f} CPU cores)")
        out.append(f"   Limited by: {limit(r)}")
        for n, f in (forecast(r, r.get("prices") or [r["price"]] * 3) or {}).items():
            out.append("3. {}: {:.1f} hours ({:.1f} to {:.1f}), ${:.2f} (${:.2f} to ${:.2f}) without data and setup".format(
                n, f["hours"][1], f["hours"][0], f["hours"][2], f["dollars"][1], f["dollars"][0], f["dollars"][2]))
        if r.get("net_mb_s"):
            out.append(f"   Fetching the {FULL_GB} GB of data once: {FULL_GB * 1000 / r['net_mb_s'] / 3600:.1f} hours at the measured {r['net_mb_s']:.0f} MB/s")
        out.append(f"4. Stop and start: {r.get('resume', {}).get('verdict', 'not done')}")
        out.append(f"   The machine's own timer can destroy it: {r.get('destroyed_itself', 'not tried')}")
        out += bullet_lines(r)
        out += [f"   problem: {x}" for x in r["problems"]]
    return "\n".join(out)


# ---------------------------------------------------------------- commands

def set_signals():
    def stop(num, _):
        raise Interrupted(f"signal {num}")
    for s in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(s, stop)


def read_key(path):
    path = path.expanduser()
    if not path.exists():
        return None
    if path.stat().st_mode & 0o077:
        raise SystemExit(f"{path} can be read by others; run: chmod 600 {path}")
    if any((p / ".git").exists() for p in path.resolve().parents):
        raise SystemExit(f"{path} is inside a git repository; move it out")
    key = path.read_text().split()
    if len(key) > 1:
        raise SystemExit(f"{path} must hold one line with the key and nothing else")
    return key[0] if key else None


def load_payload(folder):
    man = json.loads((folder / "MANIFEST.json").read_text())
    extra = {p.name for p in folder.iterdir()} - set(FILES) - {"MANIFEST.json"}
    if set(man["files"]) != set(FILES) or extra:
        raise SystemExit(f"unexpected files in {folder}: {sorted(extra)}")
    for name, f in man["files"].items():
        if hashlib.sha256((folder / name).read_bytes()).hexdigest() != f["sha256"]:
            raise SystemExit(f"{name} is not the file in the manifest")
    return man


def load_references(folder, manifest):
    out = {}
    for p in sorted(folder.glob("reference-*.json")):
        ref = json.loads(p.read_text())
        if ref["files"] == {k: v["sha256"] for k, v in manifest["files"].items() if k in ("check.bin", "init.bin", "sample.rfp")}:
            out[ref["name"]] = ref
        else:
            say(f"{p.name} belongs to other files; ignored")
    return out


def run(a):
    payload = STATE / "payload"
    manifest = load_payload(payload)
    reference = load_references(HERE, manifest) | load_references(STATE, manifest)
    if not reference:
        raise SystemExit("no reference losses for these files")
    ledger = Ledger(STATE / "ledger.json", a.limit)
    key = read_key(a.key_file)
    print("Files that would leave the house:" if not a.rent else "Files that leave the house:")
    for n, f in manifest["files"].items():
        print(f"  {f['bytes'] / 1e6:7.1f} MB  {n}")
    print(f"  src.tar holds {len([n for n in manifest['source_files'] if '.' in n.rsplit('/', 1)[-1]])} files, all public: trainers, licence, remote.sh")
    print(f"Losses are compared with: {', '.join(reference)}")
    print(f"Spent so far, at most: ${ledger.total():.2f} of ${ledger.limit:.2f}")
    if key is None:
        if a.rent:
            raise SystemExit(f"no key in {a.key_file} (missing or empty)")
        print(f"No key in {a.key_file}, so no offers can be shown. Price limits: " + ", ".join(f"{g} ${c:.2f}/h for {m} min" for g, (c, m) in GPUS.items()))
        return
    api = Api(key)
    lock = open(STATE / "lock", "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        raise SystemExit("another trial is running") from None
    print(f"Credit: {api.credit()}")
    left = api.labelled(LABEL)
    if left:
        raise SystemExit(f"machines from an earlier run exist: {[i['id'] for i in left]}; run cleanup first")
    set_signals()
    top, results = STATE / "results" / time.strftime("%Y%m%d-%H%M%S"), []
    for gpu in a.gpu or GPUS:
        cap, minutes = GPUS[gpu]
        for attempt in (1, 2):
            offers = api.offers(gpu, cap, minutes)
            if not offers:
                say(f"no suitable {gpu} under ${cap:.2f}/h")
                break
            prices = sorted(hourly(o) for o in offers)
            o = offers[min(attempt - 1, len(offers) - 1)]
            say(f"{gpu}: {len(offers)} offers, ${prices[0]:.2f} to ${prices[-1]:.2f}; taking ${hourly(o):.2f}/h, {o.get('cpu_name')}, "
                f"{o['cpu_cores_effective']:.0f} cores, {o.get('geolocation')}; at worst ${worst(o, minutes):.2f}")
            if not a.rent:
                print(f"  dry run: nothing rented. {'Fits' if ledger.total() + worst(o, minutes) <= ledger.limit else 'DOES NOT FIT'} the limit.")
                break
            try:
                r = use(api, o, gpu, minutes, ledger, top / f"{gpu[-4:]}-{attempt}", payload, manifest, reference, key_file=a.key_file)
            except Stop as e:
                say(f"{gpu}: {e}")
                break
            r["prices"] = [prices[0], statistics.median(prices), prices[-1]]
            (top / f"{gpu[-4:]}-{attempt}" / "result.json").write_text(json.dumps(r, indent=1))
            results.append(r)
            if r.get("speed") or not r["destroyed"]:
                break       # a second machine only if the first one never got to work
        if results and not results[-1]["destroyed"]:
            break
    if a.rent:
        text = report(results) + f"\n\nSpent by all runs, at most: ${ledger.total():.2f}. Credit now: {api.credit()}. Logs: {top}"
        print(text)
        if top.exists():
            (top / "report.txt").write_text(text + "\n")
        if any(not r["destroyed"] for r in results):
            sys.exit(3)


def reference(a):
    """The check on this machine: with its GPU, or with `--cpu` on the processor."""
    payload = a.payload or STATE / "payload"
    manifest = load_payload(payload)
    out, checks = STATE / "reference-work", {}
    (out / "out").mkdir(parents=True, exist_ok=True)
    for n in ("sample.rfp", "check.bin", "init.bin"):
        if not (out / n).exists():
            (out / n).symlink_to((payload / n).resolve())
    env = {**os.environ, "LD_LIBRARY_PATH": f"{Path.home()}/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib"}
    for layout in LAYOUTS:
        for n in (8, 64):
            name = f"check-{layout}-{n}"
            cmd = trainer(layout, *check_args(layout, n, name), half=not a.cpu, exe=str(a.trainer.expanduser().resolve()))
            r = subprocess.run([*a.prefix.split(), *cmd], cwd=out, env=env, capture_output=True, text=True)
            if r.returncode or ("kernels cuda (" in r.stdout) == a.cpu:
                raise SystemExit(f"{name} failed: {(r.stdout + r.stderr)[-400:]}")
            net = out / "out" / f"{name}.bin"
            checks[name] = {"losses": losses(r.stdout), "net": hashlib.sha256(net.read_bytes()).hexdigest()}
            say(f"{name}: {checks[name]['losses']}")
            for p in (out / "out").glob(f"{name}.*"):
                p.unlink()
    ref = {"name": a.name, "files": {k: v["sha256"] for k, v in manifest["files"].items() if k in ("check.bin", "init.bin", "sample.rfp")}, "checks": checks}
    (STATE / f"reference-{a.name.replace(' ', '-')}.json").write_text(json.dumps(ref, indent=1) + "\n")


def watchdog(a):
    """Destroys the machines with one label at a set time, if the main script has not."""
    signal.signal(signal.SIGHUP, signal.SIG_IGN)
    api = Api(read_key(a.key_file))
    while now() < a.at:
        sleep(min(30, max(1, a.at - now())))
    quiet = 0
    while quiet < 3 and now() < a.at + 86400:
        try:
            found = api.labelled(a.label)
            quiet = 0 if found else quiet + 1
            for i in found:
                api.destroy(int(i["id"]))
        except ApiError:
            pass
        sleep(20)


def cleanup(a):
    api = Api(read_key(a.key_file))
    found = api.labelled(LABEL)
    for i in found:
        print(f"{i['id']} {i['label']}: {'destroyed' if api.destroy(int(i['id'])) else 'STILL THERE'}")
    print(f"{len(found)} machine(s) found; now {len(api.labelled(LABEL))}")


def main():
    if sys.argv[1:2] == ["full"]:
        import full
        sys.exit(full.main(sys.argv[2:]))
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    s = {n: sub.add_parser(n) for n in ("run", "reference", "cleanup", "watchdog", "report")}
    for n in ("run", "cleanup", "watchdog"):
        s[n].add_argument("--key-file", type=Path, default=KEY)
    s["run"].add_argument("--rent", action="store_true", help="really rent and spend; without it nothing is rented")
    s["run"].add_argument("--limit", type=float, default=LIMIT, help=f"dollars for all runs together, at most {LIMIT:.2f}")
    s["run"].add_argument("--gpu", action="append", choices=list(GPUS), help="only this one (may be repeated)")
    s["reference"].add_argument("--trainer", type=Path, default=Path("~/agent-runs/q4-merge/bin/nnue-trainer-cuda"))
    s["reference"].add_argument("--payload", type=Path)
    s["reference"].add_argument("--cpu", action="store_true")
    s["reference"].add_argument("--name", default="our GTX 1080 Ti")
    s["reference"].add_argument("--prefix", default="", help="put before the trainer, such as 'taskset -c 4-7'")
    s["watchdog"].add_argument("label")
    s["watchdog"].add_argument("at", type=float)
    s["report"].add_argument("folder", type=Path)
    a = p.parse_args()
    if a.cmd == "report":
        print(report([json.loads(f.read_text()) for f in sorted(a.folder.glob("*/result.json"))]))
    else:
        {"run": run, "reference": reference, "cleanup": cleanup, "watchdog": watchdog}[a.cmd](a)


if __name__ == "__main__":
    try:
        main()
    except (Stop, ApiError, Interrupted) as e:
        raise SystemExit(f"stopped: {e}") from None
