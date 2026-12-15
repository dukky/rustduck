#!/usr/bin/env python3
"""Vast.ai GPU training controller for Rustduck (stdlib only).

This is a spike, not a production trainer.  It does four things:

  search   rank RTX 3090 offers from the public Vast marketplace
  plan     show the exact remote commands and cost envelope for a job
  launch   create a spot instance, upload a checkout + data, start training
  watch    pull epoch checkpoints/logs, enforce max_usd/max_hours, optionally
           resume on a fresh instance
  reap     destroy labelled instances left behind by a dead controller

The trainer is the ordinary `tools/nnue-trainer-cuda` binary.  Data stays in
the trainer's streaming `.rfp`/32-byte-record path: the node builds a
manifest, passes it as `--data`, and never makes a shuffled pool copy.

Credentials are read from the environment, never from the job file:

  VAST_API_KEY   Vast.ai API token (search is public; launch/watch need it)
  VAST_SSH_KEY   private SSH key registered with the Vast account
                 (default: ~/.ssh/id_ed25519)

Vast spot instances are interruptible.  Checkpoints are written by the
trainer at epoch boundaries; `watch` copies the latest one locally.  A
preempted instance can be replaced with `launch --resume <job>`.
"""

from __future__ import annotations

import argparse
import json
import os
import shlex
import subprocess
import sys
import time
import tomllib
import urllib.error
import urllib.request
from collections import Counter
from pathlib import Path
from typing import Any, NoReturn

API = "https://console.vast.ai/api"
DEFAULT_IMAGE = "nvidia/cuda:12.8.1-devel-ubuntu24.04"
DEFAULT_SSH_KEY = "~/.ssh/id_ed25519"
STATE_DIR = Path(os.environ.get("VAST_STATE_DIR", Path.home() / ".local/state/rustduck-vast"))


def die(msg: str) -> NoReturn:
    raise SystemExit(f"vast: {msg}")


def api(method: str, path: str, payload: dict | None = None, *, auth: bool = True) -> dict:
    """Call the Vast REST API.  The token is never printed."""
    key = os.environ.get("VAST_API_KEY", "")
    if auth and not key:
        die("VAST_API_KEY is not set")
    url = API + path
    data = json.dumps(payload).encode() if payload is not None else None
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("Content-Type", "application/json")
    if key:
        req.add_header("Authorization", f"Bearer {key}")
    body = ""
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            body = r.read().decode()
    except urllib.error.HTTPError as e:
        body = e.read().decode(errors="replace")
        die(f"HTTP {e.code} {method} {path}: {body[:500]}")
    except urllib.error.URLError as e:
        die(f"network error {method} {path}: {e.reason}")
    if not body.strip():
        return {}
    try:
        out = json.loads(body)
    except json.JSONDecodeError:
        die(f"non-JSON response from {path}: {body[:300]}")
    if isinstance(out, dict) and out.get("success") is False:
        die(f"Vast error on {path}: {out.get('msg') or out}")
    return out


def filters_for(job: dict, *, gpu_name: str | None = None, max_price: float | None = None) -> dict:
    """Build the flat POST /bundles filter object used by current Vast."""
    gpu = gpu_name or job.get("gpu_name", "RTX 3090")
    price = job.get("price") if max_price is None else max_price
    f: dict[str, Any] = {
        "gpu_name": {"eq": gpu},
        "num_gpus": {"eq": 1},
        "verified": {"eq": True},
        "rentable": {"eq": True},
        "rented": {"eq": False},
        "reliability2": {"gte": float(job.get("min_reliability", 0.95))},
        "inet_down": {"gte": float(job.get("min_download_mbps", 500))},
        "disk_space": {"gte": float(job.get("disk_gb", 100))},
    }
    if job.get("min_ram_gb"):
        f["cpu_ram"] = {"gte": float(job["min_ram_gb"]) * 1024}
    if job.get("min_cores"):
        f["cpu_cores_effective"] = {"gte": float(job["min_cores"])}
    if price is not None:
        f["dph_total"] = {"lte": float(price)}
    return f


def search_offers(job: dict, *, limit: int = 20, gpu_name: str | None = None,
                  max_price: float | None = None) -> list[dict]:
    payload = {
        "limit": int(limit),
        "type": "on-demand",       # search; launch sets the interruptible bid
        "rentable": {"eq": True},
        "rented": {"eq": False},
        "order": [["dph_total", "asc"]],
    }
    payload.update(filters_for(job, gpu_name=gpu_name, max_price=max_price))
    # The flat filters above are the current /bundles API; remove the duplicate
    # order key if a future filter adds one.
    payload["order"] = [["dph_total", "asc"]]
    out = api("POST", "/v0/bundles", payload, auth=False)
    offers = out.get("offers", [])
    return sorted(offers, key=_offer_sort_key)


def _offer_sort_key(o: dict) -> tuple:
    # Prefer cheap, reliable, and with enough allocated CPU for the streaming
    # loader.  Do not blindly take the cheapest overloaded machine.
    return (
        round(float(o.get("dph_total", 999)), 6),
        -float(o.get("reliability2", 0)),
        -float(o.get("cpu_cores_effective", 0)),
    )


def offer_table(offers: list[dict]) -> str:
    lines = [
        "offer_id  $/hr    gpu        eff_cores  ram_GB  rel    cpu",
        "--------  ------  ---------  ---------  ------  -----  ---",
    ]
    for o in offers:
        ram = float(o.get("cpu_ram", 0)) / 1024
        lines.append(
            f"{str(o.get('id', '')):<8}  {float(o.get('dph_total', 0)):6.3f}  "
            f"{str(o.get('gpu_name', '')):<9}  {float(o.get('cpu_cores_effective', 0)):9.1f}  "
            f"{ram:6.1f}  {float(o.get('reliability2', 0)):5.2f}  "
            f"{str(o.get('cpu_name', ''))[:36]}"
        )
    return "\n".join(lines)


def load_job(path: str | Path) -> dict:
    p = Path(path).expanduser()
    if not p.exists():
        die(f"job file not found: {p}")
    try:
        job = tomllib.loads(p.read_text())
    except tomllib.TOMLDecodeError as e:
        die(f"{p}: {e}")
    for k in ("id", "repo", "data", "val"):
        if not job.get(k) and not (k == "data" and job.get("data_urls")):
            die(f"{p}: missing required key {k!r}")
    job["_path"] = str(p)
    job.setdefault("image", DEFAULT_IMAGE)
    job.setdefault("disk_gb", 100)
    job.setdefault("gpu_name", "RTX 3090")
    job.setdefault("ssh_key", DEFAULT_SSH_KEY)
    job.setdefault("build", True)
    job.setdefault("train_args", [])
    job.setdefault("data_urls", [])
    if not isinstance(job["train_args"], list):
        die(f"{p}: train_args must be an array")
    return job


def remote_dir(job: dict) -> str:
    return f"/workspace/{job['id']}"


def label_for(job: dict) -> str:
    return f"rustduck-{job['id']}"


def trainer_remote(job: dict) -> str:
    if job.get("trainer_bin"):
        return str(job["trainer_bin"])
    return remote_dir(job) + "/rustduck/tools/nnue-trainer-cuda/target/release/nnue-trainer-cuda"


def shell_array(items: list[str]) -> str:
    return "(\n" + "\n".join("  " + shlex.quote(str(x)) for x in items) + "\n)"


def job_env(job: dict) -> str:
    """A sourceable bash file; arrays are real bash arrays."""
    out_dir = remote_dir(job) + "/out"
    log_dir = remote_dir(job) + "/logs"
    lines = [
        f"JOB_ID={shlex.quote(str(job['id']))}",
        f"REPO_DIR={shlex.quote(remote_dir(job) + '/rustduck')}",
        f"DATA_REMOTE={shlex.quote(remote_dir(job) + '/data')}",
        f"VAL_REMOTE={shlex.quote(remote_dir(job) + '/val.bin')}",
        f"OUT_DIR={shlex.quote(out_dir)}",
        f"LOG_DIR={shlex.quote(log_dir)}",
        f"TRAINER={shlex.quote(trainer_remote(job))}",
        f"BUILD={1 if job.get('build', True) else 0}",
        f"CARGO_FEATURES={shlex.quote(str(job.get('cargo_features', 'h1-32')))}",
        f"NNUE_CUDA_ARCH={shlex.quote(str(job.get('cuda_arch', 'compute_86')))}",
        f"TRAIN_ARGS={shell_array(job.get('train_args', []))}",
        f"DATA_URLS={shell_array(job.get('data_urls', []))}",
    ]
    return "\n".join(lines) + "\n"


def onstart_for(job: dict) -> str:
    # Wait for the controller to finish rsync and touch .go.  This keeps the
    # instance useful even if the controller dies after create.
    d = shlex.quote(remote_dir(job))
    return (
        f"mkdir -p {d} && nohup bash -c '"
        f"while [ ! -f {d}/.go ]; do sleep 5; done; "
        f"cd {d} && exec bash {d}/bootstrap.sh"
        f"' > {d}/onstart.log 2>&1 &"
    )


def state_file(job: dict) -> Path:
    STATE_DIR.mkdir(parents=True, exist_ok=True)
    return STATE_DIR / f"{job['id']}.json"


def load_state(job_id: str) -> dict:
    p = STATE_DIR / f"{job_id}.json"
    if not p.exists():
        die(f"no state for {job_id}; launch it first")
    return json.loads(p.read_text())


def save_state(job: dict, state: dict) -> None:
    p = state_file(job)
    p.write_text(json.dumps(state, indent=2) + "\n")


def ssh_args(inst: dict, job: dict) -> list[str]:
    host = inst.get("ssh_host") or inst.get("public_ipaddress")
    port = inst.get("ssh_port") or inst.get("ssh_port")
    if not host or not port:
        die(f"instance {inst.get('id')} has no ssh_host/ssh_port yet")
    args = [
        "ssh", "-p", str(port),
        "-o", "StrictHostKeyChecking=no",
        "-o", "UserKnownHostsFile=/dev/null",
        "-o", "ConnectTimeout=15",
        "-i", str(Path(job.get("ssh_key", DEFAULT_SSH_KEY)).expanduser()),
    ]
    return args + [f"root@{host}"]


def ssh_e(inst: dict, job: dict) -> str:
    a = ssh_args(inst, job)
    return " ".join(shlex.quote(x) for x in a)


def remote(inst: dict, job: dict, command: str, *, check: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(ssh_args(inst, job) + [command], check=check)


def rsync(inst: dict, job: dict, src: str, dst: str, *, extra: list[str] | None = None,
          check: bool = True) -> subprocess.CompletedProcess:
    host = inst.get("ssh_host") or inst.get("public_ipaddress")
    port = inst.get("ssh_port")
    remote_spec = f"root@{host}:{dst}"
    cmd = ["rsync", "-az", "--partial", "--info=progress2", "-e", ssh_e(inst, job)]
    if extra:
        cmd += extra
    cmd += [src, remote_spec]
    return subprocess.run(cmd, check=check)


def get_instance(instance_id: int) -> dict:
    out = api("GET", f"/v0/instances/{instance_id}")
    if isinstance(out, dict) and "instances" in out:
        return out["instances"]
    return out


def list_instances() -> list[dict]:
    out = api("GET", "/v1/instances")
    if isinstance(out, dict):
        out = out.get("instances", out.get("data", []))
    return out if isinstance(out, list) else []


def wait_ssh(inst: dict, job: dict, timeout: float = 600) -> dict:
    deadline = time.time() + timeout
    while time.time() < deadline:
        cur = get_instance(int(inst["id"]))
        st = str(cur.get("actual_status") or cur.get("status") or "")
        if st in ("exited", "stopped", "error"):
            die(f"instance {inst['id']} ended before SSH: {st}")
        if (cur.get("ssh_host") or cur.get("public_ipaddress")) and cur.get("ssh_port"):
            try:
                r = subprocess.run(ssh_args(cur, job) + ["true"], timeout=20,
                                   stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                if r.returncode == 0:
                    return cur
            except subprocess.TimeoutExpired:
                pass
        time.sleep(10)
    die(f"SSH not ready on instance {inst['id']} after {timeout:.0f}s")


def budget_check(state: dict, *, max_usd: float | None = None, max_hours: float | None = None) -> tuple[float, float, bool]:
    spent = float(state.get("spent_usd", 0.0))
    elapsed = max(0.0, time.time() - float(state.get("created_ts", time.time()))) / 3600.0
    # Vast bills from creation; use the offer's dph as the controller's cap.
    cost = max(spent, elapsed * float(state.get("dph_total", 0.0)))
    over = (max_usd is not None and cost > max_usd) or (max_hours is not None and elapsed > max_hours)
    return cost, elapsed, over


def create_instance(job: dict, offer: dict) -> dict:
    payload: dict[str, Any] = {
        "image": job["image"],
        "disk": float(job.get("disk_gb", 100)),
        "label": label_for(job),
        "runtype": "ssh",
        "cancel_unavail": True,
        "onstart": onstart_for(job),
    }
    if job.get("price") is not None:
        payload["price"] = float(job["price"])
    if job.get("env"):
        payload["env"] = job["env"]
    out = api("PUT", f"/v0/asks/{offer['id']}", payload)
    if "new_contract" not in out:
        die(f"create returned no new_contract: {out}")
    iid = int(out["new_contract"])
    return {"id": iid}


def upload_job(inst: dict, job: dict, *, resume: str | None = None, data: bool = True) -> None:
    rd = remote_dir(job)
    remote(inst, job, f"mkdir -p {shlex.quote(rd + '/out')} {shlex.quote(rd + '/logs')} "
                      f"{shlex.quote(rd + '/data')} {shlex.quote(rd + '/rustduck')}")
    # Minimal CUDA images may not ship rsync/curl; the controller needs rsync
    # before it can upload anything, and data_urls can need curl.
    remote(inst, job, "command -v rsync >/dev/null 2>&1 && command -v curl >/dev/null 2>&1 || "
                      "(export DEBIAN_FRONTEND=noninteractive; apt-get update -qq && "
                      "apt-get install -y -qq rsync curl)")
    repo = Path(job["repo"]).expanduser()
    if not repo.exists():
        die(f"repo path not found: {repo}")
    # Source-only: trainer builds from this; do not upload target/ or .git.
    rsync(inst, job, str(repo) + "/", rd + "/rustduck/",
          extra=["--exclude", "target", "--exclude", ".git", "--exclude", "net"])
    val = Path(job["val"]).expanduser()
    if not val.exists():
        die(f"val file not found: {val}")
    # Single-file destination: parent is the remote directory.
    rsync(inst, job, str(val), rd + "/val.bin")
    if data and not job.get("data_urls"):
        src = Path(job["data"]).expanduser()
        if not src.exists():
            die(f"data path not found: {src}")
        rsync(inst, job, str(src).rstrip("/") + "/", rd + "/data/")
    if resume:
        rp = Path(resume).expanduser()
        if not rp.exists():
            die(f"resume checkpoint not found: {rp}")
        rsync(inst, job, str(rp), rd + "/out/run.ckpt")
    # job.env and bootstrap.sh are small; write them via SSH rather than relying
    # on the caller's checkout matching the job file.
    env = job_env(job)
    script = Path(__file__).with_name("bootstrap.sh").read_text()
    for name, text in (("job.env", env), ("bootstrap.sh", script)):
        p = subprocess.run(ssh_args(inst, job) + [f"cat > {shlex.quote(rd + '/' + name)}"],
                           input=text, text=True, check=True)
    remote(inst, job, f"chmod +x {shlex.quote(rd + '/bootstrap.sh')} && touch {shlex.quote(rd + '/.go')}")


def launch(job: dict, *, offer: dict | None = None, resume: str | None = None,
           dry_run: bool = False, timeout: float = 900) -> dict:
    if dry_run:
        print("offer:", offer or "search")
        print("onstart:", onstart_for(job))
        print("job.env:\n" + job_env(job))
        print("data:", job.get("data_urls") or job.get("data"))
        print("budget: max_usd=%s max_hours=%s price=%s" % (job.get("max_usd"), job.get("max_hours"), job.get("price")))
        return {}
    if not offer:
        offers = search_offers(job, limit=int(job.get("offer_limit", 10)))
        if not offers:
            die("no offers matched the job filters")
        offer = offers[0]
        print(f"chosen offer {offer['id']} ${offer['dph_total']:.3f}/h "
              f"{offer.get('cpu_name')} {offer.get('cpu_cores_effective')} cores")
    old = state_file(job)
    if old.exists():
        st = json.loads(old.read_text())
        if st.get("instance_id"):
            die(f"state already has instance {st['instance_id']}; destroy it or use another job id")
    inst = create_instance(job, offer)
    st = {
        "job_id": job["id"], "job_path": job["_path"], "instance_id": inst["id"],
        "offer_id": offer["id"], "dph_total": float(offer.get("dph_total", 0)),
        "created_ts": time.time(), "spent_usd": 0.0, "max_usd": job.get("max_usd"),
        "max_hours": job.get("max_hours"), "label": label_for(job),
    }
    save_state(job, st)
    print(f"created instance {inst['id']} (offer {offer['id']}); waiting for SSH...")
    cur = wait_ssh({"id": inst["id"]}, job, timeout=timeout)
    upload_job(cur, job, resume=resume)
    print(f"uploaded; training started on {cur.get('ssh_host')}:{cur.get('ssh_port')}")
    print(f"watch: python3 scripts/vast/vast.py watch --run {job['id']}")
    return st


def current_instance(run: str) -> tuple[dict, dict, dict]:
    st = load_state(run)
    job = load_job(st["job_path"])
    inst = get_instance(int(st["instance_id"]))
    return st, job, inst


def watch(run: str, *, interval: float = 60.0, max_usd: float | None = None,
          max_hours: float | None = None, destroy_on_done: bool = False) -> int:
    st, job, inst = current_instance(run)
    local = STATE_DIR / run / "out"
    local.mkdir(parents=True, exist_ok=True)
    if max_usd is None:
        max_usd = st.get("max_usd")
    if max_hours is None:
        max_hours = st.get("max_hours")
    last_status = None
    while True:
        cur = get_instance(int(st["instance_id"]))
        status = str(cur.get("actual_status") or cur.get("status") or "unknown")
        cost, elapsed, over = budget_check(st, max_usd=max_usd, max_hours=max_hours)
        if status != last_status:
            print(f"instance {st['instance_id']}: {status}  ${cost:.3f}  {elapsed:.2f}h", flush=True)
            last_status = status
        if over:
            print(f"BUDGET/HOURS reached (${cost:.3f}, {elapsed:.2f}h); destroying", flush=True)
            destroy_instance(int(st["instance_id"]))
            return 2
        if status in ("running",):
            host = cur.get("ssh_host") or cur.get("public_ipaddress")
            try:
                cmd = ["rsync", "-az", "--partial", "-e", ssh_e(cur, job),
                       f"root@{host}:{remote_dir(job)}/out/", str(local) + "/"]
                subprocess.run(cmd, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                log = ["rsync", "-az", "--partial", "-e", ssh_e(cur, job),
                       f"root@{host}:{remote_dir(job)}/logs/", str(STATE_DIR / run / "logs") + "/"]
                subprocess.run(log, check=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            except Exception as e:
                print(f"sync warning: {e}", flush=True)
            done = subprocess.run(ssh_args(cur, job) + [f"test -f {shlex.quote(remote_dir(job) + '/out/run.bin')}"],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).returncode == 0
            if done:
                print("training finished; run.bin/checkpoints are in", local, flush=True)
                if destroy_on_done:
                    destroy_instance(int(st["instance_id"]))
                return 0
        elif status in ("exited", "stopped", "error"):
            print(f"instance ended ({status}); latest local checkpoint: {local}/run.ckpt", flush=True)
            return 1
        time.sleep(interval)


def destroy_instance(iid: int) -> None:
    api("DELETE", f"/v0/instances/{iid}")
    print(f"destroyed instance {iid}")


def destroy_run(run: str) -> None:
    st = load_state(run)
    destroy_instance(int(st["instance_id"]))
    st["instance_id"] = None
    st["destroyed_ts"] = time.time()
    p = STATE_DIR / f"{run}.json"
    p.write_text(json.dumps(st, indent=2) + "\n")


def reap(*, prefix: str = "rustduck-", dry_run: bool = False) -> int:
    n = 0
    for inst in list_instances():
        label = str(inst.get("label") or "")
        if not label.startswith(prefix):
            continue
        iid = inst.get("id") or inst.get("instance_id")
        if iid is None:
            continue
        print(("would destroy " if dry_run else "destroying ") + f"{iid} {label}")
        if not dry_run:
            destroy_instance(int(iid))
        n += 1
    return n


def cmd_search(args: argparse.Namespace) -> None:
    job = {"gpu_name": args.gpu, "disk_gb": args.disk, "min_reliability": args.reliability}
    offers = search_offers(job, limit=args.limit, gpu_name=args.gpu, max_price=args.max_price)
    if args.json:
        print(json.dumps(offers, indent=2))
    else:
        print(offer_table(offers))


def cmd_plan(args: argparse.Namespace) -> None:
    job = load_job(args.job)
    launch(job, dry_run=True)


def cmd_launch(args: argparse.Namespace) -> None:
    job = load_job(args.job)
    offer = None
    if args.offer:
        offer = {"id": args.offer, "dph_total": job.get("price", 0), "cpu_name": "forced",
                 "cpu_cores_effective": 0}
    launch(job, offer=offer, resume=args.resume, dry_run=args.dry_run)


def cmd_watch(args: argparse.Namespace) -> None:
    sys.exit(watch(args.run, interval=args.interval, max_usd=args.max_usd,
                   max_hours=args.max_hours, destroy_on_done=args.destroy_on_done))


def main(argv: list[str] | None = None) -> None:
    ap = argparse.ArgumentParser(prog="vast.py")
    sub = ap.add_subparsers(dest="cmd", required=True)

    s = sub.add_parser("search")
    s.add_argument("--gpu", default="RTX 3090")
    s.add_argument("--disk", type=float, default=100)
    s.add_argument("--price", type=float, default=None)
    s.add_argument("--max-price", dest="max_price", type=float, default=None)
    s.add_argument("--reliability", type=float, default=0.95)
    s.add_argument("--limit", type=int, default=10)
    s.add_argument("--json", action="store_true")
    s.set_defaults(func=cmd_search)

    p = sub.add_parser("plan")
    p.add_argument("--job", required=True)
    p.set_defaults(func=cmd_plan)

    l = sub.add_parser("launch")
    l.add_argument("--job", required=True)
    l.add_argument("--offer", type=int)
    l.add_argument("--resume", help="local checkpoint to upload and resume")
    l.add_argument("--dry-run", action="store_true")
    l.set_defaults(func=cmd_launch)

    w = sub.add_parser("watch")
    w.add_argument("--run", required=True, help="job id")
    w.add_argument("--interval", type=float, default=60)
    w.add_argument("--max-usd", type=float)
    w.add_argument("--max-hours", type=float)
    w.add_argument("--destroy-on-done", action="store_true")
    w.set_defaults(func=cmd_watch)

    d = sub.add_parser("destroy")
    d.add_argument("--run", required=True)
    d.set_defaults(func=lambda a: destroy_run(a.run))

    r = sub.add_parser("reap")
    r.add_argument("--prefix", default="rustduck-")
    r.add_argument("--dry-run", action="store_true")
    r.set_defaults(func=lambda a: print(f"{reap(prefix=a.prefix, dry_run=a.dry_run)} instance(s)"))

    args = ap.parse_args(argv)
    args.func(args)


if __name__ == "__main__":
    main()
