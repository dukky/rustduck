#!/usr/bin/env python3
"""From the trained kb64-a net to games in minutes, on the desktop (docs/archive/kb64a-full-run.md). Python standard library only.

  kb64a_after_fast.py prep               now, without the net: clone, builds, fitting sample (one shared thread)
  kb64a_after_fast.py watch              waits for the net, then runs `games` and `rest`; start it detached
  kb64a_after_fast.py games [--rehearse] the net at home -> READY.json: finer output layer, rule 1, engine against trainer, bench, hashes
  kb64a_after_fast.py rest [--rehearse]  the neuron order and every test -> branch nnue-kb64a-full and FINAL.json; before any TIMED test

It never submits a test and never pushes to main. The engine reads the net at run time (EvalFile), so `games` compiles nothing.
While `games` runs, this machine's OpenBench worker is stopped; it is started again whatever happens.
"""
import sys
if sys.path[0].endswith("scripts"):
    del sys.path[0]         # this folder's queue.py would hide Python's own `queue`, which the thread pool needs
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time

HOME = Path.home()
AGENTS, DATA = HOME / "agent-runs", HOME / "rustduck-data"
W = AGENTS / "kb64a-after"
RUN = AGENTS / "kb64a-full/full"            # where the rented machine's files arrive
REPO = W / "repo"
TRAINER = AGENTS / "q4-merge/bin/nnue-trainer"          # the reviewed trainer of the run
MANIFEST = AGENTS / "gpu1221/mix-files.txt"
VALS = {"val-g13": DATA / "val-g13.bin", "val-g19": DATA / "val-g19.bin", "val-t80-mar": DATA / "t80/val-t80-mar.bin"}
GAMES_BRANCH = "kb64a-games-full"           # main plus the active layout; its committed net is the wrong one, only for EVALFILE
CPUS = "0-3,8-11"                           # 4-7 belong to the net trainer
THREADS = 8
WTS_BYTES = 40 + 4 * 75925776
SHIPPED, NEEDED = 0.021148, 0.000020        # rule 1: mean of val-g19 and T80 March
LAYOUT = "kb64-a"
SLOT = [str(AGENTS / "cpu.sh")]             # one shared thread
ENV = {**os.environ, "PATH": f"{HOME}/.cargo/bin:{os.environ['PATH']}"}
TRAILER = ("Co-Authored-By: Claude Code <noreply@anthropic.com>\n"
           "Claude-Session: https://claude.ai/code/session_01RJs7Dxos7dFpMq12X9vUCh")
START = time.time()


class Bad(Exception):
    pass


def say(text):
    line = f"{time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())} +{time.time() - START:5.0f} s  {text}"
    print(line, flush=True)
    with (W / "after.log").open("a") as f:
        print(line, file=f)


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while b := f.read(1 << 22):
            h.update(b)
    return h.hexdigest()


def run(cmd, **kw):
    kw.setdefault("env", ENV)
    r = subprocess.run([str(x) for x in cmd], capture_output=True, text=True, **kw)
    if r.returncode:
        raise Bad(f"{' '.join(map(str, cmd))[:160]} failed: {(r.stdout + r.stderr)[-1200:]}")
    return r.stdout


def write(name, row):
    tmp = W / (name + ".tmp")
    tmp.write_text(json.dumps(row, indent=1) + "\n")
    tmp.replace(W / name)


def git(*a):
    return run(["git", "-C", REPO, *a]).strip()


# ---------------------------------------------------------------- before the net is there

def prep():
    W.mkdir(exist_ok=True)
    if not REPO.exists():
        run(["git", "clone", "-q", "https://github.com/dukky/rustduck.git", REPO])
        for k, v in (("user.name", "%an"), ("user.email", "%ae")):       # as the project's other commits
            git("config", k, git("log", "-1", f"--format={v}", "origin/main"))
    git("fetch", "-q", "origin")
    git("checkout", "-q", "--detach", f"origin/{GAMES_BRANCH}")
    head, base = git("rev-parse", "HEAD"), git("rev-parse", "HEAD~1")
    run(["git", "-C", REPO, "merge-base", "--is-ancestor", base, "origin/main"])
    if git("diff", "--name-only", "HEAD~1", "HEAD") != "src/nnue.rs" or "+pub(crate) const KING_LAYOUT: KingLayout = LAYOUT_KB64_A;" not in git("diff", "HEAD~1", "HEAD"):
        raise Bad(f"{GAMES_BRANCH} is not main plus the active layout")
    for name, flags in (("avx512", "-C target-cpu=native"), ("avx2", "-C target-cpu=x86-64-v3")):
        env = {**ENV, "RUSTFLAGS": flags, "CARGO_TARGET_DIR": str(W / f"tgt-{name}")}
        run([*SLOT, "cargo", "build", "--release"], cwd=REPO, env=env)
        shutil.copy(W / f"tgt-{name}/release/rustduck", W / f"engine-{name}")
        say(f"engine {name} built")
    env = {**ENV, "RUSTFLAGS": "-C target-cpu=native", "CARGO_TARGET_DIR": str(W / "tgt-avx512")}
    out = run([*SLOT, "cargo", "test", "--release", "--no-run", "--message-format=json", "--bin", "rustduck"], cwd=REPO, env=env)
    exe = [r["executable"] for r in map(json.loads, filter(None, out.splitlines())) if r.get("executable") and r.get("profile", {}).get("test")]
    shutil.copy(exe[-1], W / "tests")
    say("tests built")
    if not (W / "fit.bin").exists():        # 200,000 training positions per output bucket (the rarest holds 8% of them)
        run([*SLOT, TRAINER, "sample", "--list", MANIFEST, "--n", "3000000", "--seed", "78", "--out", W / "fit.part"])
        (W / "fit.part").replace(W / "fit.bin")
        say("fitting sample drawn")
    write("PREP.json", {"head": head, "base": base, "fit": sha(W / "fit.bin")})
    say(f"ready for the net: engine {head[:8]} on main {base[:8]}")


# ---------------------------------------------------------------- the net is there

def the_net(folder):
    """(net, weights, done.json's row), or None while something is missing."""
    try:
        done = json.loads((folder / "done.json").read_text())
    except (OSError, ValueError):
        return None
    net = folder / done["net"].rsplit("/", 1)[-1]
    wts = net.with_suffix(".wts")
    if not net.exists() or not wts.exists() or wts.stat().st_size != WTS_BYTES or sha(net) != done["sha256"]:
        return None
    return net, wts, done


class Worker:
    """The OpenBench worker of this machine, off while its processors are needed."""

    def __enter__(self):
        self.on = subprocess.run(["systemctl", "--user", "is-active", "-q", "ob-worker"]).returncode == 0
        if self.on:
            run(["systemctl", "--user", "stop", "ob-worker"])

    def __exit__(self, *_):
        if self.on:
            run(["systemctl", "--user", "start", "ob-worker"])
            say("OpenBench worker started again")


def signature(engine, net, **env):
    out = run(["taskset", "-c", CPUS, engine], input=f"setoption name EvalFile value {net}\nbench\nevalhash\nquit\n", env={**ENV, **env})
    sig = dict(re.findall(r"^(Nodes searched|Eval hash|NNUE eval hash|NNUE SIMD)\s*:\s*(\S+)", out, re.M))
    if len(sig) != 4:
        raise Bad(f"no bench or hashes from {engine}: {out[-500:]}")
    return sig


def fixture(net, name):
    """The trainer's evaluations of `net` on 2,000 positions of val-g19."""
    out = run(["taskset", "-c", CPUS, TRAINER, "fen-eval", "--net", net, "--buckets", "8", "--king-buckets", LAYOUT, "--fens", W / "fens.txt"])
    if len(out.splitlines()) != 2000:
        raise Bad(f"{len(out.splitlines())} evaluations from the trainer, 2000 expected")
    (W / name).write_text(out)
    return W / name


def agrees(net, fix, **env):
    r = subprocess.run(["taskset", "-c", CPUS, W / "tests", "head_matches_trainer_fixture", "--nocapture"], capture_output=True, text=True, cwd=REPO,
                       env={**ENV, "RUSTDUCK_HEAD_NET": str(net), "RUSTDUCK_HEAD_FIXTURE": str(fix), **env})
    m = re.search(r"mean ([\d.]+) cp, p95 [\d.]+, max ([\d.]+)", r.stdout + r.stderr)
    if r.returncode or not m or "1 passed" not in r.stdout:
        raise Bad(f"engine and trainer disagree: {(r.stdout + r.stderr)[-800:]}")
    return m[0]


def games(rehearse):
    spec = importlib.util.spec_from_file_location("head_check", REPO / "scripts/head_check.py")
    head_check = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(head_check)
    found = the_net(RUN)
    if not found:
        raise Bad(f"no whole net in {RUN}")
    net, wts, done = found
    prepared = json.loads((W / "PREP.json").read_text())
    for n in ("READY.json", "FINAL.json", "CLOSED.json"):
        (W / n).unlink(missing_ok=True)
    say(f"net {net.name} {done['sha256'][:8]} is home and whole")
    with Worker():
        fine = W / "fine.bin"
        mine, old = {"weights": sha(wts), "fit": prepared["fit"]}, W / "OUTFIT.json"
        if old.exists() and json.loads(old.read_text()) == mine | {"fine": sha(fine) if fine.exists() else None}:
            say("the fit of an earlier attempt is used again")
            out = (W / "outfit.log").read_text()
        else:
            old.unlink(missing_ok=True)
            out = run(["taskset", "-c", CPUS, TRAINER, "outfit", "--net", wts, "--data", W / "fit.bin", "--king-buckets", LAYOUT, "--threads", THREADS,
                       *[x for v in VALS.values() for x in ("--val", v)], "--out", fine])
            (W / "outfit.log").write_text(out)
            write("OUTFIT.json", mine | {"fine": sha(fine)})
        v = {(a, b): float(c) for a, b, c in re.findall(r"^(float|plain export|fitted export) (val-g1[39]|val-t80-mar)\.bin ([\d.]+)", out, re.M)}
        for s in VALS:
            say(f"{s}: plain export {v['plain export', s]:.7f}, finer output layer {v['fitted export', s]:.7f}")
            if s in done["losses"] and abs(v["plain export", s] - float(done["losses"][s])) > 1.1e-6:
                raise Bad(f"{s}: the weights give {v['plain export', s]}, the run's net gave {done['losses'][s]}: they are not the same net")
        kind = "fitted export"
        if any(v["fitted export", s] > v["plain export", s] for s in VALS):     # then the export without it: nothing is assumed about it
            kind = "plain export"
            fine = W / "plain.bin"
            run([sys.executable, REPO / "scripts/net_pack.py", net, fine, "--hidden", "1536", "--kb", "64"])
            say("the finer output layer is worse on a held-out set: the PLAIN export is used, and rule 1 judges it")
        mean = (v[kind, "val-g19"] + v[kind, "val-t80-mar"]) / 2
        passed = mean <= SHIPPED - NEEDED + 1e-9
        say(f"rule 1: mean {mean:.7f}, shipped {SHIPPED}: {mean - SHIPPED:+.7f}, needed {-NEEDED:+.6f}: {'games' if passed else 'CLOSED, no games'}")
        if not passed and not rehearse:
            write("CLOSED.json", {"mean": mean, "shipped": SHIPPED, "net": done["sha256"]})
            return False
        with VALS["val-g19"].open("rb") as f:
            (W / "fens.txt").write_text("".join(head_check.rec_to_fen(f.read(32)) + "\n" for _ in range(2000)))
        fix = fixture(fine, "fixture-fine.txt")
        with ThreadPoolExecutor(5) as pool:
            jobs = [pool.submit(agrees, fine, fix), pool.submit(agrees, fine, fix, RUSTDUCK_NO_AVX512="1"),
                    pool.submit(signature, W / "engine-avx512", fine), pool.submit(signature, W / "engine-avx2", fine, RUSTDUCK_NO_AVX512="1")]
            a, b, x, y = [j.result() for j in jobs]
        say(f"engine against trainer: AVX-512 {a}; AVX2 {b}")
        if (x.pop("NNUE SIMD"), y.pop("NNUE SIMD")) != ("avx512", "avx2") or x != y:
            raise Bad(f"AVX-512 and AVX2 differ: {x} {y}")
        # The embedded net of this build is another one: the same hash would mean that EvalFile was not read.
        if signature(W / "engine-avx512", "")["NNUE eval hash"] == x["NNUE eval hash"]:
            raise Bad("the engine did not read the new net")
        say(f"bench {x['Nodes searched']}, hashes {x['Eval hash']} {x['NNUE eval hash']}, the same on AVX-512 and AVX2")
    write("READY.json", {"net": str(fine), "sha256": sha(fine), "network": sha(fine)[:8].upper(), "bench": x["Nodes searched"], "nnue_hash": x["NNUE eval hash"],
                         "dev": prepared["head"], "base": prepared["base"], "mean": mean, "output_layer": kind, "rule_1": passed, "rehearsal": rehearse, "seconds": round(time.time() - START)})
    say("READY: fixed-node games can start (READY.json)")
    return True


def rest(rehearse):
    """Everything else the net needs before a timed test, on one shared thread, from the main of this moment."""
    ready = json.loads((W / "READY.json").read_text())
    name = "kb64a-rehearsal" if rehearse else "kb64a-full"
    git("fetch", "-q", "origin")
    for b in (f"nnue-{name}", f"{name}-fixture"):
        if git("branch", "--list", b):
            git("branch", "-D", b)
    net, _, _ = the_net(RUN)
    say("engine against trainer, 8-bit export: " + agrees(net, fixture(net, "fixture-plain.txt")))
    git("checkout", "-q", "-B", f"{name}-fixture", "origin/main")
    shutil.copy(W / "fixture-fine.txt", REPO / "net/head_fixture.txt")
    git("commit", "-q", "-am", f"Head fixture of the {name} net [skip ci]", "-m", TRAILER)
    out = run([*SLOT, sys.executable, "scripts/netloop.py", "embed", "--net", ready["net"], "--name", name, "--base", f"{name}-fixture", "--hidden", "1536", "--buckets", "8",
               "--king-buckets", LAYOUT, "--head", "--no-push", "--no-record", "--allow-incomplete-record", "--notes", "Full-size kb64-a net, docs/archive/kb64a-full-run.md"], cwd=REPO,
              env={**ENV, "RUSTFLAGS": "-C target-cpu=native"})
    (W / "embed.log").write_text(out)
    branch = f"nnue-{name}"
    message = re.sub(r"\n*Co-Authored-By: .*\n*\Z", "", git("log", "-1", "--format=%B", branch)) + "\n\n" + TRAILER + "\n"
    new = run(["git", "-C", REPO, "commit-tree", f"{branch}^{{tree}}", "-p", f"{branch}^", "-F", "-"], input=message).strip()
    git("update-ref", f"refs/heads/{branch}", new)
    bench = re.search(r"^bench: (\d+) nodes", out, re.M)[1]
    same = git("diff", "--name-only", ready["base"], "origin/main", "--", "src") == ""
    if same and bench != ready["bench"]:
        raise Bad(f"the embedded net has bench {bench}, the games were given {ready['bench']}: STOP THE GAMES")
    order = re.search(r"^Neuron order .*$", message, re.M)
    if not rehearse:
        git("push", "-q", "origin", f"{branch}:{branch}")
    write("FINAL.json", {"branch": branch, "commit": new, "bench": bench, "main": git("rev-parse", "origin/main"), "same_search_as_the_games": same,
                         "order": order and order[0], "pushed": not rehearse, "seconds": round(time.time() - START)})
    say(f"FINAL: {branch} {new[:8]}{' (not pushed)' if rehearse else ' pushed'}, bench {bench}; {order and order[0]} All tests, perft and selftest passed")


def watch(rehearse):
    """Waits for the net, or for a run that ended without one."""
    say(f"waiting for {RUN}/done.json")
    while not the_net(RUN):
        ended = RUN / "ended"
        if ended.exists() and ended.read_text().strip() != "0":
            write("CLOSED.json", {"ended": ended.read_text().strip()})
            say(f"the run ended with {ended.read_text().strip()} and without a net")
            return
        time.sleep(15)
    global START
    START = time.time()
    if games(rehearse):
        rest(rehearse)


def main():
    global RUN
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("cmd", choices=("prep", "watch", "games", "rest"))
    p.add_argument("--rehearse", action="store_true", help="go on although rule 1 fails; push nothing")
    p.add_argument("--run", type=Path, help="another folder with a net (only with --rehearse)")
    a = p.parse_args()
    if a.run:
        if not a.rehearse:
            p.error("--run is for rehearsals")
        RUN = a.run
    W.mkdir(exist_ok=True)
    try:
        prep() if a.cmd == "prep" else {"watch": watch, "games": games, "rest": rest}[a.cmd](a.rehearse)
    except Exception as e:
        say(f"FAILED in {a.cmd}: {type(e).__name__} {e}")
        write("FAILED.json", {"step": a.cmd, "why": str(e)[-1500:]})
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
