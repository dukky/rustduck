#!/usr/bin/env python3
"""Times a ready folder (build.sh, run.sh) on a rented RTX 5090 and destroys the machine. Runs on the desktop; Python standard library only.

  pack.py run            shows the machines and the worst cost; rents nothing
  pack.py run --rent     rents one interruptible machine, sends the folder, builds, runs, brings results.txt home, destroys
  pack.py cleanup        destroys every machine with this tool's label

At most $0.50 for everything this tool ever rents (ledger-pack.json) and 45 minutes from the order. The machine is destroyed at the end, on any
error, when it is paused or taken away (nothing waits for it), by a watchdog process here and by its own timer. It shares nothing with a
training run: own label, ledger, lock and folder. An order that Vast refuses costs nothing and is repeated with another offer.
"""
import argparse
import base64
import fcntl
import re
import shlex
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import full  # noqa: E402
import kb64a_pull  # noqa: E402
import trial as T  # noqa: E402

LABEL, CAP, MINUTES = "gpu-pack-", 0.50, 45
KEEP_CREDIT = 4.80          # dollars that belong to the training run
LIM = T.Limits(LABEL, 20, (6.0, 1.0), 0.03, 0.98, 200, 23000, True)
FOLDER = Path("~/agent-runs/gpu-search/pack-5090").expanduser()
WATTS = 575
NOT_ON = {110783}           # the training run's host
ORDERS = 12
JOB = r"""cd /root/trial/pack-5090 && rm -f results.txt
export DEBIAN_FRONTEND=noninteractive
echo "## $(date -u +%T) machine"
nvidia-smi --query-gpu=name,driver_version,power.limit,power.max_limit,clocks.max.sm,clocks.max.mem,memory.total,pcie.link.gen.max --format=csv
lscpu | grep -E 'Model name|^CPU\(s\)|MHz'; nproc; uname -r
echo "## $(date -u +%T) compiler"
apt-get update -qq && apt-get install -y -qq --no-install-recommends build-essential cuda-nvcc-12-8 cuda-cudart-dev-12-8 > /dev/null || exit 11
export NVCC=$(ls /usr/local/cuda*/bin/nvcc | head -1); $NVCC --version | tail -2
echo "## $(date -u +%T) build"
./build.sh || exit 12
echo "## $(date -u +%T) run"
TOTAL=1200 TRY=20 LONG=60 ./run.sh; echo "run.sh ended with $?"
n=$(sed -n 's/^== new is fastest with \([0-9]*\) games.*/\1/p' results.txt | tail -1)
export RG_KEEP_FREE_MB=1000
if [ "${n:-0}" -gt 0 ]; then
  for x in "10000 120" "5000 180"; do set -- $x
    nvidia-smi --query-gpu=power.draw,clocks.sm,memory.used,utilization.gpu --format=csv,noheader,nounits -lms 500 > smi.tmp & w=$!
    timeout -k 2 $(($2 + 45)) bin/new --net data/rustduck.nnue --starts data/starts.bin --resume data/games.5000 --nodes $1 --lanes $n --budget 1 --seconds $2 --a keep=7 > long.tmp 2>&1; rc=$?
    kill $w; wait $w 2> /dev/null
    { echo "-- long: new, $n games, $1 nodes, $2 s, code $rc: $(grep ^RESULT long.tmp || tail -1 long.tmp)"
      tail -$((2 * $2 - 10)) smi.tmp | awk -F, '{p+=$1;c+=$2;u+=$4}END{if(NR)printf "   %.0f W, %.0f MHz, card busy %.0f%%\n", p/NR, c/NR, u/NR}'; } | tee -a results.txt
  done
fi
echo "## $(date -u +%T) end"; [ -s results.txt ]
"""


def plan(api, dollars):
    """(over the full power limit first, then dollars at worst) offers with a bid of 1.5 times the minimum, or what the money allows, but never under 1.1."""
    found = {o["id"]: o for _ in range(2) for o in api.offers("RTX 5090", 2.0, MINUTES, LIM)}
    out = []
    for o in found.values():
        if o.get("machine_id") in NOT_ON:
            continue
        for f in (1.5, 1.4, 1.3, 1.2, 1.1):
            x = T.at_bid(o, f * float(o["min_bid"]), LIM)
            if T.worst(x, MINUTES, LIM) <= dollars:
                out.append(x)
                break
    return sorted(out, key=lambda o: (float(o.get("gpu_max_power") or 0) < WATTS, T.worst(o, MINUTES, LIM)))


class Alive:
    """The Vast connection of one machine: once it has run, anything but "running" ends the job."""

    def __init__(self, api):
        self.api, self.ran = api, False

    def __getattr__(self, name):
        return getattr(self.api, name)

    def instance(self, iid):
        i = self.api.instance(iid)
        st = (i or {}).get("actual_status")
        self.ran = self.ran or st == "running"
        if self.ran and st != "running" or st in ("exited", "stopped", "offline"):
            raise T.Stop(f"the machine is {st or 'gone'}: taken away")
        return i


def job(m, sh, home):
    """Runs JOB on the machine and prints its output as it comes. Returns the exit code."""
    rc, _ = sh.run(f"cd /root/trial && printf %s {shlex.quote(JOB)} > job.sh && {{ nohup setsid bash -c 'bash job.sh; echo $? > job.rc' > job.log 2>&1 < /dev/null & }}")
    if rc:
        raise T.Stop("the job did not start")
    seen, code, looked, silent = 0, None, 0, 0
    while m.left() > 90:
        T.sleep(5)
        rc, out = sh.run(f"cat /root/trial/job.rc 2> /dev/null; echo; tail -c +{seen + 1} /root/trial/job.log | head -c 100000 | base64 -w 0")
        if rc == 0:
            head, _, text = out.partition("\n")
            raw = base64.b64decode(text.strip())
            seen, silent = seen + len(raw), 0
            print(raw.decode(errors="replace"), end="", flush=True)
            if head.strip().isdigit() and not raw:
                code = int(head)
                break
        else:
            silent += 1
            if silent >= 6:
                m.api.instance(m.id)
                raise T.Stop("the machine does not answer")
        if T.now() - looked >= 20:
            looked = T.now()
            try:
                m.api.instance(m.id)
            except T.ApiError as e:
                T.say(f"asking for the machine: {e}")
    try:
        home.mkdir(parents=True, exist_ok=True)
        kb64a_pull.fetch(sh.cmd(sh.at, "")[:-1], "/root/trial/pack-5090", "results.txt", home)
        T.say(f"HOME: {home / 'results.txt'}")
    except Exception as e:      # its lines are in this log too
        T.say(f"results.txt did not come home: {type(e).__name__} {e}")
    if code is None:
        raise T.Stop("the time is over")
    return code


def use(api, o, ledger, folder, home, key_file, make_shell, watchdog):
    folder.mkdir(parents=True)
    label, t0 = f"{LABEL}{int(T.now())}", T.now()
    sh, deadline = make_shell(folder), t0 + 60 * MINUTES
    price, extra = T.hourly(o, LIM), T.traffic(o, LIM)
    ledger.reserve(label, T.worst(o, MINUTES, LIM))
    m = T.Machine(Alive(api), sh, None, deadline, folder, {})
    dog, result = watchdog(label, deadline + 60, key_file), None
    try:
        m.id = T.rent(api, o, label, sh.pubkey, deadline, LIM)
        T.say(f"rented: machine {m.id} at ${price:.3f}/h; gone by {time.strftime('%H:%M', time.gmtime(deadline))} UTC at the latest")
        inst = m.wait_up(480)
        T.say(f"Vast charges ${float(inst.get('dph_total') or 0):.3f}/h")
        if float(inst.get("dph_total") or 0) > price * 1.02 + 0.005:
            raise T.Stop("dearer than the offer")
        T.say("sending the folder")
        if not sh.put(FOLDER.parent, [FOLDER.name], 400):
            raise T.Stop("sending failed")
        result = job(m, sh, home)
    except Exception as e:      # whatever it is, the machine goes
        T.say(f"PROBLEM: {type(e).__name__} {e}")
        result = str(e)
    finally:
        refused = str(result).startswith("renting refused")
        gone = full.finish(api, ledger, label, m, dog, price, 0 if refused else extra, t0)
        if gone and refused:
            dog.terminate()
    return result, gone, refused


def run(a, make_shell=T.Ssh, watchdog=T.start_watchdog):
    if not a.rent:
        return go(a, make_shell, watchdog)
    with open(T.STATE / "lock-pack", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        T.set_signals()
        return go(a, make_shell, watchdog)


def go(a, make_shell, watchdog):
    if not all((FOLDER / x).exists() for x in ("build.sh", "run.sh", "data")):
        raise T.Stop(f"{FOLDER} is not the folder")
    api, ledger = full.connect_api(a.key_file), T.Ledger(T.STATE / "ledger-pack.json", CAP, CAP)
    if api.labelled(LABEL):
        raise T.Stop("a machine of this tool exists: use cleanup")
    top, no, gone = T.STATE / "results-pack" / time.strftime("%Y%m%d-%H%M%S"), set(), True
    for n in range(ORDERS):
        credit = float(api.credit())
        dollars = min(ledger.limit - ledger.total(), credit - KEEP_CREDIT)
        rows = [o for o in plan(api, dollars) if o["id"] not in no and (not a.machine or o.get("machine_id") == a.machine)]
        print(f"Credit ${credit:.2f}, ${KEEP_CREDIT:.2f} of it kept for the training run. Spent by this tool: ${ledger.total():.2f} of ${CAP:.2f}")
        if not rows:
            print("No suitable machine within this money.")
            return 1
        for o in rows[:6]:
            print(f"  {o.get('machine_id')} bid {o['bid']:.3f} (minimum {float(o['min_bid']):.3f}), {T.hourly(o, LIM):.3f}/h, at worst ${T.worst(o, MINUTES, LIM):.2f}; {float(o.get('gpu_max_power') or 0):.0f} W, "
                  f"{o['inet_down']:.0f} Mbit/s, {o.get('reliability'):.3f}, {o.get('cpu_name')}, {o.get('geolocation')}")
        if not a.rent:
            print("Dry run: nothing rented. The first line would be taken.")
            return 0
        result, gone, refused = use(api, rows[0], ledger, top / str(n), top, a.key_file, make_shell, watchdog)
        if not refused:
            break
        no.add(rows[0]["id"])
        T.sleep(2)
    print(f"PACK OVER: {result}. Machine {'destroyed' if gone else 'NOT CONFIRMED DESTROYED'}. At most ${ledger.total():.2f}. Files: {top}")
    return 3 if not gone else 0 if result == 0 else 1


def cleanup(a):
    api = full.connect_api(a.key_file)
    found = api.labelled(LABEL)
    for i in found:
        print(f"{i['id']}: {'destroyed' if api.destroy(int(i['id'])) else 'STILL THERE'}")
    print(f"{len(found)} machine(s) found")
    return 3 if api.labelled(LABEL) else 0


def main(argv):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("cmd", choices=("run", "cleanup"))
    p.add_argument("--rent", action="store_true", help="really rent and spend")
    p.add_argument("--machine", type=int, help="only this Vast machine")
    p.add_argument("--key-file", type=Path, default=T.KEY)
    a = p.parse_args(argv)
    try:
        return run(a) if a.cmd == "run" else cleanup(a)
    except BlockingIOError:
        print("stopped: another pack run is active")
    except (T.Stop, T.ApiError, T.Interrupted) as e:
        print(f"stopped: {e}")
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
