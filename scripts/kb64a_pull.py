#!/usr/bin/env python3
"""Copies a rented kb64a run home while it trains (docs/archive/kb64a-full-run.md). Runs on the desktop.

kb64a_pull.py --ssh "<ssh command with host>" --out ~/agent-runs/kb64a-full/full [--every 1800] [--then "<command>"]

Every file arrives whole (checksum) or not at all. When the launcher has ended (the file `ended` holds its exit code)
and everything is home, it runs --then, which should destroy the machine, and exits with the launcher's code.
Exit 4: the machine did not answer for an hour; --then is NOT run. It never decides about money: the machine's own
timer and the watchdog do that.
"""
import argparse
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import time

# Checkpoints first: a log may be ahead of its checkpoint, never behind.
WANTED = [r"\w+\.safe\.ckpt", r"(main\.e32\.bin|cont\.e16\.bin)(\.rel)?", r"qat\.e\d+\.(bin|bin\.rel|wts)", r"\w+\.log\d*", r"\w+\.json", r"ended"]

moved = 0       # bytes that arrived, whole files or not: traffic costs money


def say(text):
    print(time.strftime("%Y-%m-%dT%H:%M:%SZ ", time.gmtime()) + text, flush=True)


def remote(ssh, command, timeout=120):
    r = subprocess.run([*ssh, command], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=timeout)
    if r.returncode:
        raise OSError(f"exit {r.returncode}: {r.stderr[-200:].strip()}")
    return r.stdout


def fetch(ssh, folder, name, out):
    """A hard link holds the file still while the launcher replaces it."""
    global moved
    pin = f".pull-{name}"
    want = remote(ssh, f"cd {folder} && ln -f {name} {pin} && sha256sum {pin}", 600).split()[0]
    part, h = out / (name + ".part"), hashlib.sha256()
    p = subprocess.Popen([*ssh, f"cat {folder}/{pin}; rm -f {folder}/{pin}"], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
    try:
        with part.open("wb") as f:
            while b := p.stdout.read(1 << 20):
                moved += len(b)
                h.update(b)
                f.write(b)
            f.flush()
            os.fsync(f.fileno())
    finally:
        p.kill()
        p.wait()
    if h.hexdigest() != want:
        raise OSError(f"{name} arrived damaged")
    part.replace(out / name)


def pull(ssh, folder, out, have):
    """Copies what changed; returns the launcher's exit code once it has ended."""
    rows = [x.split() for x in remote(ssh, f"cd {folder} && stat -c '%n %s %Y' * ").splitlines()]
    for pattern in WANTED:
        for name, size, mtime in rows:
            if re.fullmatch(pattern, name) and have.get(name) != (size, mtime):
                fetch(ssh, folder, name, out)
                have[name] = (size, mtime)
                if int(size) > 1 << 20:
                    say(f"home: {name}, {int(size) / 1e6:.0f} MB")
    return int((out / "ended").read_text()) if "ended" in have else None


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--ssh", required=True)
    p.add_argument("--folder", default="/root/kb64a/run/full")
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--every", type=float, default=1800)
    p.add_argument("--then")
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    (a.out / "ended").unlink(missing_ok=True)
    have, good, code = {}, time.time(), None
    while code is None:
        try:
            code = pull(a.ssh.split(), a.folder, a.out, have)
            good = time.time()
        except (OSError, subprocess.TimeoutExpired) as e:
            say(f"PROBLEM {e}")
            if time.time() - good > 3600 + a.every:
                say("the machine has not answered for an hour; look at it now")
                return 4
        if code is None:
            time.sleep(a.every if time.time() - good < 1 else min(60, a.every))
    say(f"the run ended with {code}; everything is home in {a.out}")
    if a.then:
        subprocess.run(a.then, shell=True, check=True)
    return code


if __name__ == "__main__":
    sys.exit(main())
