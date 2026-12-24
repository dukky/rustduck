#!/usr/bin/env python3
"""Training data to and from the private Cloudflare R2 bucket. One file, Python standard library only (nothing to install).

At home (desktop), with both keys in ~/.config/rustduck/r2.env:
  r2.py plan --pin <pin.json> [--pin ...]      lists what would be sent; no network, no keys
  r2.py check                                  the write key writes, the read key reads and cannot write (one tiny object)
  r2.py upload --pin <pin.json> [--pin ...]    sends everything; run it again after any stop, it goes on where it was
  r2.py read-env | ssh ... 'umask 077; cat > r2.env'    the read key alone, for the rented machine
On the rented machine (needs only python3):
  r2.py download --env-file r2.env --out data  fetches and checks everything; run it again after any stop

Every 64 MB part has a SHA-256 in MANIFEST.json, which is sent last: without it the upload is not complete.
"""
import argparse
import datetime
import hashlib
import hmac
import http.client
import json
import multiprocessing
import multiprocessing.connection
import os
import re
import shutil
import ssl
import subprocess
import sys
import threading
import time
import urllib.parse
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

BUCKET = "rustduck-training"
ENV = Path("~/.config/rustduck/r2.env").expanduser()
STATE = Path("~/agent-runs/vast-trial/r2-state").expanduser()
PART = 64 << 20
SOURCES = 116
NOTICE = """The files in this folder are Leela Chess Zero test80 training data (https://storage.lczero.org/files/training_data/),
converted to Rustduck's packed format. They are made available under the Open Database License 1.0
(https://opendatacommons.org/licenses/odbl/1-0/); the contents are under the Database Contents License 1.0.
"""
sleep = time.sleep      # replaced in the tests


class Fail(Exception):
    pass


# ---------------------------------------------------------------- keys and requests

def read_env(path, role):
    """The account and one of the two keys, never both."""
    path = path.expanduser()
    if not path.exists():
        raise SystemExit(f"{path} does not exist")
    if path.stat().st_mode & 0o077:
        raise SystemExit(f"{path} can be read by others; run: chmod 600 {path}")
    v = {}
    for line in path.read_text().splitlines():
        m = re.fullmatch(r"\s*(?:export\s+)?(R2_[A-Z_]+)\s*=\s*['\"]?([^'\"\s]*)['\"]?\s*", line)
        if m:
            v[m[1]] = m[2]
    names = ["R2_ACCOUNT_ID", f"R2_{role}_KEY_ID", f"R2_{role}_SECRET"]
    missing = [n for n in names if not v.get(n)]
    if missing:
        raise SystemExit(f"{path} lacks {', '.join(missing)}")      # names only, never values
    return [v[n] for n in names], v


def sign(method, host, path, query, headers, payload_sha, key_id, secret, when, region="auto"):
    """AWS signature version 4, as R2 wants it. Returns all headers to send."""
    day, stamp = when[:8], when
    h = {k.lower(): str(v).strip() for k, v in headers.items()} | {"host": host, "x-amz-date": stamp, "x-amz-content-sha256": payload_sha}
    names = ";".join(sorted(h))
    q = "&".join(f"{urllib.parse.quote(k, safe='-_.~')}={urllib.parse.quote(str(v), safe='-_.~')}" for k, v in sorted(query.items()))
    canonical = "\n".join([method, urllib.parse.quote(path, safe="/-_.~"), q, *(f"{k}:{h[k]}" for k in sorted(h)), "", names, payload_sha])
    scope = f"{day}/{region}/s3/aws4_request"
    text = "\n".join(["AWS4-HMAC-SHA256", stamp, scope, hashlib.sha256(canonical.encode()).hexdigest()])
    k = ("AWS4" + secret).encode()
    for x in (day, region, "s3", "aws4_request"):
        k = hmac.new(k, x.encode(), hashlib.sha256).digest()
    sig = hmac.new(k, text.encode(), hashlib.sha256).hexdigest()
    h["authorization"] = f"AWS4-HMAC-SHA256 Credential={key_id}/{scope}, SignedHeaders={names}, Signature={sig}"
    return q, h


class Limiter:
    """Shared by all connections: at most `rate` bytes per second (0 = no limit)."""

    def __init__(self, rate):
        self.rate, self.at, self.lock = rate, time.monotonic(), threading.Lock()

    def wait(self, n):
        if self.rate:
            with self.lock:
                self.at = max(self.at, time.monotonic() - 0.2) + n / self.rate
                pause = self.at - time.monotonic()
            if pause > 0:
                time.sleep(pause)


class R2:
    def __init__(self, account, key_id, secret, rate=0, server=None):
        self.key_id, self.secret, self.limiter = key_id, secret, Limiter(rate)
        self.server = server            # (host, port), plain http, in the tests only
        self.host = f"{server[0]}:{server[1]}" if server else f"{account}.r2.cloudflarestorage.com"

    def call(self, method, key, query=None, body=b"", headers=None, tries=8, ok=(200, 204, 206), sha=None):
        """One request, repeated after network and server errors. Returns (status, headers, body)."""
        path, last = f"/{BUCKET}/{key}", None
        sha = sha or hashlib.sha256(body).hexdigest()
        for i in range(tries):
            if i:
                sleep(min(60, 2 ** i))
            when = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%SZ")
            q, h = sign(method, self.host, path, query or {}, headers or {}, sha, self.key_id, self.secret, when)
            c = (http.client.HTTPConnection(*self.server, timeout=60) if self.server
                 else http.client.HTTPSConnection(self.host, timeout=60, context=ssl.create_default_context()))
            try:
                c.putrequest(method, urllib.parse.quote(path, safe="/-_.~") + (f"?{q}" if q else ""), skip_host=True, skip_accept_encoding=True)
                for k, v in h.items():
                    c.putheader(k, v)
                c.putheader("content-length", str(len(body)))
                c.endheaders()
                for at in range(0, len(body), 1 << 16):
                    self.limiter.wait(len(body[at:at + (1 << 16)]))
                    c.send(body[at:at + (1 << 16)])
                r = c.getresponse()
                pieces = []         # joined once: adding to one string copied a 64 MB part dozens of times
                while piece := r.read(1 << 20):
                    pieces.append(piece)
                data = b"".join(pieces)
                if method != "HEAD" and r.length:
                    raise OSError("answer cut short")
                if r.status in ok:
                    return r.status, {k.lower(): v for k, v in r.getheaders()}, data
                last = f"{r.status} {data[:300].decode(errors='replace')}"
                if r.status < 500 and r.status not in (408, 429):
                    raise Fail(f"{method} {key}: {last}")
            except (OSError, http.client.HTTPException) as e:
                last = f"{type(e).__name__} {e}"
            finally:
                c.close()
        raise Fail(f"{method} {key}: {last}")

    def head(self, key):
        try:
            return self.call("HEAD", key)[1]
        except Fail as e:
            if ": 404 " in str(e):
                return None
            raise


# ---------------------------------------------------------------- what is sent

def sources(pins, expected=SOURCES):
    """The training files of the real nets, from their launchers' pins; all pins must name the same unchanged files."""
    lists, held_out = [], set()
    for p in pins:
        d = json.loads(Path(p).read_text())
        lists.append([(s["resolved"], s["bytes"], s["mtime_ns"]) for s in d["ordered_sources"]])
        held_out |= {v["resolved"] for k, v in d["inputs"].items() if "val" in k}
        data = Path(d["data"])
    if any(x != lists[0] for x in lists):
        raise SystemExit("the pins name different training files")
    if len(lists[0]) != expected:
        raise SystemExit(f"{len(lists[0])} training files, {expected} expected")
    # Every held-out file we know, by identity on disk, and by content where the size is equal.
    held = {Path(h) for h in held_out} | {f for f in data.rglob("*val*") if f.is_file() and f.suffix in (".bin", ".rfp")}
    held = [h for h in held if h.exists()]
    nodes = {(h.stat().st_dev, h.stat().st_ino) for h in held}
    out = []
    for path, size, mtime in lists[0]:
        p = Path(path)
        st = p.stat()
        if (st.st_size, st.st_mtime_ns) != (size, mtime):
            raise SystemExit(f"{p.name} is not the file the nets were trained on")
        key = str(p.relative_to(data))
        name = key.lower()
        if "val" in name or "leafset" in name or "mar" in name or re.search(r"2024-?03", name) or (st.st_dev, st.st_ino) in nodes:
            raise SystemExit(f"{key} is a held-out set")
        for h in held:
            if h.stat().st_size == size and sha_file(h) == sha_file(p):
                raise SystemExit(f"{key} is a copy of the held-out set {h.name}")
        out.append((key, p, size, mtime))
    if len({k for k, *_ in out}) != len(out):
        raise SystemExit("two files with one name")
    return out


def sha_file(p):
    with open(p, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def hashes(path, size):
    """SHA-256 of the whole file and of each part."""
    whole, parts = hashlib.sha256(), []
    with open(path, "rb") as f:
        while b := f.read(PART):
            whole.update(b)
            parts.append(hashlib.sha256(b).hexdigest())
    if len(parts) != (size + PART - 1) // PART:
        raise Fail(f"{path.name} changed while it was read")
    return {"bytes": size, "sha256": whole.hexdigest(), "parts": parts}


def save(path, obj):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(obj))
    tmp.replace(path)


def read_part(path, i):
    with open(path, "rb") as f:
        f.seek(i * PART)
        return f.read(PART)


def upload_file(r2, key, path, info, state, workers, progress):
    """One file in parts. The state file remembers the parts already there."""
    have = r2.head(key)
    if have and int(have.get("content-length", -1)) == info["bytes"] and have.get("x-amz-meta-sha256") == info["sha256"]:
        progress(info["bytes"], False)
        return
    st = json.loads(state.read_text()) if state.exists() else {}
    if st.get("sha256") != info["sha256"]:
        _, _, xml = r2.call("POST", key, {"uploads": ""}, headers={"x-amz-meta-sha256": info["sha256"]})
        st = {"sha256": info["sha256"], "id": re.search(rb"<UploadId>([^<]+)</UploadId>", xml)[1].decode(), "etags": {}}
        save(state, st)

    def send(i):
        body = read_part(path, i)
        if hashlib.sha256(body).hexdigest() != info["parts"][i]:
            raise Fail(f"{key} changed on disk")
        # The part's hash is signed, so R2 refuses a damaged part.
        _, h, _ = r2.call("PUT", key, {"partNumber": i + 1, "uploadId": st["id"]}, body, sha=info["parts"][i])
        return i, h["etag"], len(body)

    n = len(info["parts"])
    progress(sum(min(PART, info["bytes"] - int(i) * PART) for i in st["etags"]), False)
    try:
        with ThreadPoolExecutor(workers) as pool:
            jobs = [pool.submit(send, i) for i in range(n) if str(i) not in st["etags"]]
            try:
                for j in as_completed(jobs):
                    i, etag, size = j.result()
                    st["etags"][str(i)] = etag
                    save(state, st)
                    progress(size, True)
            except BaseException:
                pool.shutdown(wait=False, cancel_futures=True)
                raise
        xml = "".join(f"<Part><PartNumber>{i + 1}</PartNumber><ETag>{st['etags'][str(i)]}</ETag></Part>" for i in range(n))
        _, _, answer = r2.call("POST", key, {"uploadId": st["id"]}, f"<CompleteMultipartUpload>{xml}</CompleteMultipartUpload>".encode())
        if b"<Error>" in answer:
            raise Fail(f"{key}: {answer[:300].decode(errors='replace')}")
    except Fail as e:
        if "NoSuchUpload" in str(e):        # R2 drops unfinished uploads after a week
            state.unlink(missing_ok=True)
        raise
    have = r2.head(key)
    if not have or int(have["content-length"]) != info["bytes"]:
        raise Fail(f"{key} is not complete after the upload")
    state.unlink(missing_ok=True)


def upload(r2, files, state, workers):
    """Everything, then the manifest."""
    state.mkdir(parents=True, exist_ok=True)
    total, done, sent, t0 = sum(s for _, _, s, _ in files), 0, 0, time.monotonic()
    known = state / "hashes.json"
    seen = json.loads(known.read_text()) if known.exists() else {}
    shown = [0.0]

    def progress(n, new):
        nonlocal done, sent
        done, sent = done + n, sent + n * new
        t = time.monotonic()
        if t - shown[0] > 60 or done == total:
            shown[0] = t
            rate = sent / max(1e-9, t - t0)
            left = f", {(total - done) / rate / 3600:.1f} h left" if rate else ""
            print(f"{time.strftime('%H:%M:%S')} {done / 1e9:.1f} of {total / 1e9:.1f} GB, {rate * 8 / 1e6:.0f} Mbit/s{left}", flush=True)

    manifest = {"part": PART, "files": {}}
    for key, path, size, mtime in files:
        tag = f"{key} {size} {mtime}"
        if tag not in seen:
            seen[tag] = hashes(path, size)
            save(known, seen)
        info = manifest["files"][key] = seen[tag]
        before = done
        for attempt in range(3):
            try:
                upload_file(r2, key, path, info, state / (key.replace("/", "_") + ".json"), workers, progress)
                break
            except Fail as e:
                print(f"{key}: {e}", flush=True)
                done = before
                if attempt == 2:
                    raise
                sleep(30)
    r2.call("PUT", "t80/NOTICE.txt", body=NOTICE.encode())
    r2.call("PUT", "MANIFEST.json", body=json.dumps(manifest).encode())
    print(f"complete: {len(files)} files, {total / 1e9:.1f} GB, manifest written", flush=True)


# ---------------------------------------------------------------- the rented machine

def fetch_parts(r2, out, files, part, tasks, workers):
    """One process's share of a parallel download: checked parts at their places in the .part files."""
    fds = {}

    def fetch(task):
        key, i, old = task
        f, fd = files[key], fds[key]
        at, size = i * part, min(part, files[key]["bytes"] - i * part)
        if old and hashlib.sha256(os.pread(fd, size, at)).hexdigest() == f["parts"][i]:
            return
        for _ in range(4):
            _, _, b = r2.call("GET", key, headers={"range": f"bytes={at}-{at + size - 1}"}, ok=(206,))
            if len(b) == size and hashlib.sha256(b).hexdigest() == f["parts"][i]:
                b = memoryview(b)
                while b:
                    n = os.pwrite(fd, b, at)
                    at, b = at + n, b[n:]
                return
        raise Fail(f"{key} part {i} arrives damaged")

    try:
        for key in {t[0] for t in tasks}:
            fds[key] = os.open(out / (key + ".part"), os.O_RDWR)
        with ThreadPoolExecutor(workers) as pool:
            list(pool.map(fetch, tasks))
        for fd in fds.values():
            os.fsync(fd)
    except Fail as e:
        print(f"stopped: {e}", flush=True)
        os._exit(1)


def download_parallel(r2, out, workers, procs, part, todo):
    """The parts of all files over several processes: one Python process checks and decrypts only about 90 MB/s."""
    t0, tasks, total = time.monotonic(), [], sum(f["bytes"] for f in todo.values())
    for key, f in todo.items():
        tmp = out / (key + ".part")
        tmp.parent.mkdir(parents=True, exist_ok=True)
        old = tmp.exists()
        with open(tmp, "r+b" if old else "w+b") as fh:
            fh.truncate(f["bytes"])
        tasks += [(key, i, old) for i in range(len(f["parts"]))]
    ctx = multiprocessing.get_context("fork")
    ps = [ctx.Process(target=fetch_parts, args=(r2, out, todo, part, tasks[n::procs], workers)) for n in range(procs)]
    for p in ps:
        p.start()
    try:
        while any(p.is_alive() for p in ps):
            multiprocessing.connection.wait([p.sentinel for p in ps if p.is_alive()], 15)
            if any(p.exitcode for p in ps):
                raise Fail("a download process failed")
            have = sum((out / (k + ".part")).stat().st_blocks * 512 for k in todo)
            print(f"{have / 1e9:.1f} of {total / 1e9:.1f} GB at {have / 1e6 / (time.monotonic() - t0):.0f} MB/s", flush=True)
        if any(p.exitcode for p in ps):
            raise Fail("a download process failed")
    finally:
        for p in ps:
            p.kill()
            p.join()
    for key in todo:        # every process has checked and stored all its parts
        (out / (key + ".part")).replace(out / key)


def download(r2, out, workers, smallest=None, manifest=None, procs=1):
    """`manifest`: a file with the same content for a few files, for a rehearsal before the upload is complete."""
    man = json.loads(manifest.read_text() if manifest else r2.call("GET", "MANIFEST.json")[2])
    part, files = man["part"], man["files"]
    if smallest:        # a rehearsal: the few smallest, in the order of training
        few = sorted(files, key=lambda k: files[k]["bytes"])[:smallest]
        files = {k: f for k, f in files.items() if k in few}
    out.mkdir(parents=True, exist_ok=True)
    for key in files:
        if key.startswith("/") or ".." in key.split("/"):
            raise Fail(f"bad name {key}")
    todo = {k: f for k, f in files.items() if not ((out / k).exists() and (out / k).stat().st_size == f["bytes"])}
    need = sum(f["bytes"] - ((out / (k + ".part")).stat().st_blocks * 512 if (out / (k + ".part")).exists() else 0) for k, f in todo.items())
    if need > shutil.disk_usage(out).free - (2 << 30):
        raise Fail(f"{need / 1e9:.0f} GB needed, not enough room")
    t0, got = time.monotonic(), 0
    if procs > 1:
        download_parallel(r2, out, workers, procs, part, todo)
        todo = {}
    for key, f in todo.items():
        final, tmp = out / key, out / (key + ".part")
        final.parent.mkdir(parents=True, exist_ok=True)
        old = tmp.exists()
        with open(tmp, "r+b" if old else "w+b") as fh:
            fh.truncate(f["bytes"])
            fd = fh.fileno()

            def fetch(i):
                at, size = i * part, min(part, f["bytes"] - i * part)
                if old and hashlib.sha256(os.pread(fd, size, at)).hexdigest() == f["parts"][i]:
                    return 0
                for _ in range(4):
                    _, _, b = r2.call("GET", key, headers={"range": f"bytes={at}-{at + size - 1}"}, ok=(206,))
                    if len(b) == size and hashlib.sha256(b).hexdigest() == f["parts"][i]:
                        while b:
                            n = os.pwrite(fd, b, at)
                            at, b = at + n, b[n:]
                        return size
                raise Fail(f"{key} part {i} arrives damaged")

            with ThreadPoolExecutor(workers) as pool:
                got += sum(pool.map(fetch, range(len(f["parts"]))))
            os.fsync(fd)
        tmp.replace(final)      # only a file whose every part was checked gets its name
        print(f"{key}: ok, {got / 1e9:.1f} GB at {got / 1e6 / max(1e-9, time.monotonic() - t0):.0f} MB/s", flush=True)
    (out / "t80").mkdir(exist_ok=True)
    if not manifest:        # sent last, like the manifest
        (out / "t80" / "NOTICE.txt").write_bytes(r2.call("GET", "t80/NOTICE.txt")[2])
    (out / "sources.list").write_text("".join(k + "\n" for k in files))     # in the order of training; `--data sources.list`
    print(f"complete: {len(files)} files", flush=True)


# ---------------------------------------------------------------- commands

def check(write, read):
    """Rights of the two keys, with one tiny object that is removed again."""
    write.call("PUT", "check.txt", body=b"check")
    try:
        if read.call("GET", "check.txt")[2] != b"check":
            raise Fail("the read key read something else")
        try:
            read.call("PUT", "check-read-key.txt", body=b"x", tries=1)
        except Fail as e:
            if ": 403 " not in str(e):
                raise
        else:
            write.call("DELETE", "check-read-key.txt")
            raise Fail("THE READ KEY CAN WRITE; make a new one with 'Object Read only'")
    finally:
        write.call("DELETE", "check.txt")
    print("the write key writes; the read key reads and cannot write")


def gentle():
    """Lowest priority, on the net trainer's processors."""
    os.nice(19)
    if hasattr(os, "sched_setaffinity"):
        os.sched_setaffinity(0, {4, 5, 6, 7} & os.sched_getaffinity(0) or os.sched_getaffinity(0))
    if shutil.which("ionice"):
        subprocess.run(["ionice", "-c", "3", "-p", str(os.getpid())], check=False)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    s = {n: sub.add_parser(n) for n in ("plan", "check", "upload", "read-env", "download")}
    for n in ("check", "upload", "read-env", "download"):
        s[n].add_argument("--env-file", type=Path, default=ENV)
    for n in ("plan", "upload"):
        s[n].add_argument("--pin", action="append", required=True)
    s["upload"].add_argument("--mbit", type=float, default=120)
    s["upload"].add_argument("--workers", type=int, default=4)
    s["download"].add_argument("--out", type=Path, required=True)
    s["download"].add_argument("--workers", type=int, default=12)
    s["download"].add_argument("--procs", type=int, default=1, help="processes, each with that many workers")
    s["download"].add_argument("--smallest", type=int, help="only this many files, for a rehearsal")
    s["download"].add_argument("--manifest", type=Path, help="this file instead of the bucket's MANIFEST.json")
    a = p.parse_args()
    if a.cmd == "plan":
        files = sources(a.pin)
        for k, _, size, _ in files:
            print(f"{size / 1e9:8.2f} GB  {k}")
        total = sum(f[2] for f in files)
        print(f"{total / 1e9:8.2f} GB  {len(files)} files; {total * 8 / 120e6 / 3600:.1f} hours at 120 Mbit/s; plus t80/NOTICE.txt and MANIFEST.json")
    elif a.cmd == "check":
        check(R2(*read_env(a.env_file, "WRITE")[0]), R2(*read_env(a.env_file, "READ")[0]))
    elif a.cmd == "upload":
        import fcntl
        STATE.mkdir(parents=True, exist_ok=True)
        lock = open(STATE / "lock", "w")
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except OSError:
            raise SystemExit("an upload is running already") from None
        gentle()
        upload(R2(*read_env(a.env_file, "WRITE")[0], rate=a.mbit * 1e6 / 8), sources(a.pin), STATE, a.workers)
    elif a.cmd == "read-env":
        if sys.stdout.isatty():
            raise SystemExit("this prints a key: pipe it to the rented machine")
        v, _ = read_env(a.env_file, "READ")
        print("\n".join(f"{n}={x}" for n, x in zip(("R2_ACCOUNT_ID", "R2_READ_KEY_ID", "R2_READ_SECRET"), v)))
    else:
        v, everything = read_env(a.env_file, "READ")
        if any("WRITE" in k for k in everything):
            raise SystemExit("this file holds the write key too; a rented machine must only get the output of `read-env`")
        download(R2(*v), a.out, a.workers, a.smallest, a.manifest, a.procs)


if __name__ == "__main__":
    try:
        main()
    except Fail as e:
        raise SystemExit(f"stopped: {e}") from None
