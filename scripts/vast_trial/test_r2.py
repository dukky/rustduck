#!/usr/bin/env python3
"""Offline tests of r2.py against a pretend R2 (a local web server). Needs curl, whose own signing is the independent check.

  python3 scripts/vast_trial/test_r2.py
"""
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import threading
import unittest
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import r2  # noqa: E402

KEYS = {"WID": ("wsecret", True), "RID": ("rsecret", False)}


class Store:
    def __init__(self):
        self.objects, self.uploads, self.log, self.faults, self.lock = {}, {}, [], {}, threading.Lock()
        store = self

        class H(BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *a):
                pass

            def go(self):
                body = self.rfile.read(int(self.headers.get("content-length") or 0))
                with store.lock:
                    code, head, out = store.answer(self.command, self.path, self.headers, body)
                self.send_response(code)
                for k, v in head.items():
                    self.send_header(k, v)
                if "content-length" not in head:
                    self.send_header("content-length", str(len(out)))
                self.end_headers()
                if self.command != "HEAD":
                    self.wfile.write(out)
            do_GET = do_PUT = do_POST = do_DELETE = do_HEAD = go

        self.srv = ThreadingHTTPServer(("127.0.0.1", 0), H)
        self.at = ("127.0.0.1", self.srv.server_port)
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    def fault(self, kind):
        self.faults[kind] = self.faults.get(kind, 0) - 1
        return self.faults[kind] >= 0

    def answer(self, method, url, h, body):
        path, _, q = url.partition("?")
        query = dict(urllib.parse.parse_qsl(q, keep_blank_values=True))
        auth = re.search(r"Credential=([^/]+)/.*SignedHeaders=([^,]+), ?Signature=(\w+)", h["authorization"])
        secret, may_write = KEYS[auth[1]]
        names = [n for n in auth[2].split(";") if n not in ("host", "x-amz-date", "x-amz-content-sha256")]
        _, want = r2.sign(method, h["host"], urllib.parse.unquote(path), query, {n: h[n] for n in names}, h["x-amz-content-sha256"], auth[1], secret, h["x-amz-date"])
        if want["authorization"].split("Signature=")[1] != auth[3]:
            return 403, {}, b"SignatureDoesNotMatch"
        if hashlib.sha256(body).hexdigest() != h["x-amz-content-sha256"]:
            return 400, {}, b"XAmzContentSHA256Mismatch"
        key = urllib.parse.unquote(path).split("/", 2)[2]
        self.log.append((method, key, query))
        if self.fault("500"):
            return 500, {}, b"later"
        if method not in ("GET", "HEAD") and not may_write:
            return 403, {}, b"AccessDenied"
        if method == "POST" and "uploads" in query:
            self.uploads[u := f"u{len(self.log)}"] = {"meta": h["x-amz-meta-sha256"], "parts": {}}
            return 200, {}, f"<X><UploadId>{u}</UploadId></X>".encode()
        if "uploadId" in query:
            u = self.uploads.get(query["uploadId"])
            if u is None:
                return 404, {}, b"<Error><Code>NoSuchUpload</Code></Error>"
            if method == "PUT":
                if self.fault("stop"):
                    return 403, {}, b"stopped by the test"
                tag = f'"{hashlib.md5(body).hexdigest()}"'
                u["parts"][int(query["partNumber"])] = (tag, body)
                return 200, {"etag": tag}, b""
            want = [(int(n), t) for n, t in re.findall(r"<PartNumber>(\d+)</PartNumber><ETag>([^<]+)<", body.decode())]
            if any(u["parts"][n][0] != t for n, t in want):
                return 400, {}, b"InvalidPart"
            self.objects[key] = (b"".join(u["parts"][n][1] for n, _ in want), u["meta"])
            del self.uploads[query["uploadId"]]
            return 200, {}, b"<Done/>"
        if method == "PUT":
            self.objects[key] = (body, "")
            return 200, {}, b""
        if method == "DELETE":
            self.objects.pop(key, None)
            return 204, {}, b""
        if key not in self.objects:
            return 404, {}, b"NoSuchKey"
        data, meta = self.objects[key]
        if method == "HEAD":
            return 200, {"content-length": str(len(data)), "x-amz-meta-sha256": meta}, b""
        if h.get("range"):
            a, b = map(int, h["range"][6:].split("-"))
            data = data[a:b + 1]
            if self.fault("damage"):
                data = b"?" + data[1:]
            if self.fault("cut"):
                return 206, {"content-length": str(len(data) + 9), "connection": "close"}, data
            return 206, {}, data
        return 200, {}, data


class Case(unittest.TestCase):
    def setUp(self):
        r2.PART, r2.sleep = 1000, lambda s: None
        r2.print = lambda *a, **k: None
        self.dir, self.store = Path(tempfile.mkdtemp()), Store()
        self.data = self.dir / "data"
        rows = []
        for name, size in (("pool8.rfp", 25500), ("local/D1.rfp", 1000), ("t80/t80-2024-01-jan.rfp", 3001)):
            p = self.data / name
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(os.urandom(size))
            rows.append({"resolved": str(p), "bytes": size, "mtime_ns": p.stat().st_mtime_ns})
        (self.data / "val-g1.bin").write_bytes(b"v" * 64)
        self.pin = {"ordered_sources": rows, "data": str(self.data), "inputs": {"screen_val": {"resolved": str(self.data / "val-g1.bin")}}}
        self.w = r2.R2("acc", "WID", "wsecret", server=self.store.at)
        self.r = r2.R2("acc", "RID", "rsecret", server=self.store.at)

    def tearDown(self):
        self.store.srv.shutdown()
        self.store.srv.server_close()

    def files(self, **change):
        p = self.dir / "pin.json"
        p.write_text(json.dumps(self.pin | change))
        return r2.sources([p, p], 3)

    def up(self):
        r2.upload(self.w, self.files(), self.dir / "state", 3)

    def same(self, out):
        return all((out / s["resolved"][len(str(self.data)) + 1:]).read_bytes() == Path(s["resolved"]).read_bytes() for s in self.pin["ordered_sources"])

    def test_there_and_back(self):
        self.store.faults["500"] = 3
        self.up()
        self.store.faults.update({"damage": 2, "cut": 2, "500": 2})
        r2.download(self.r, self.dir / "out", 3)
        self.assertTrue(self.same(self.dir / "out"))
        self.assertIn("Open Database License", (self.dir / "out/t80/NOTICE.txt").read_text())
        self.assertEqual((self.dir / "out/sources.list").read_text().split(), ["pool8.rfp", "local/D1.rfp", "t80/t80-2024-01-jan.rfp"])

    def test_upload_goes_on_after_a_stop(self):
        first = self.files()
        self.store.faults["stop"] = 0
        send, n = self.w.call, [0]

        def dies(method, key, query=None, *a, **k):
            if method == "PUT" and "partNumber" in (query or {}):
                n[0] += 1
                if n[0] == 12:
                    raise KeyboardInterrupt
            return send(method, key, query, *a, **k)
        self.w.call = dies
        with self.assertRaises(KeyboardInterrupt):
            r2.upload(self.w, first, self.dir / "state", 1)
        self.assertNotIn("MANIFEST.json", self.store.objects)
        self.w.call = send
        before = len(self.store.log)
        self.up()
        again = [q["partNumber"] for m, k, q in self.store.log[before:] if k == "pool8.rfp" and "partNumber" in q]
        self.assertLess(len(again), 17)         # of 26 parts, at least 10 were kept
        self.assertEqual(self.store.objects["pool8.rfp"][0], (self.data / "pool8.rfp").read_bytes())
        before = len(self.store.log)
        self.up()
        self.assertFalse([x for x in self.store.log[before:] if "partNumber" in x[2]])      # a third run sends nothing again

    def test_forgotten_upload_starts_again(self):
        (self.dir / "state").mkdir()
        sha = hashlib.sha256((self.data / "pool8.rfp").read_bytes()).hexdigest()
        (self.dir / "state/pool8.rfp.json").write_text(json.dumps({"sha256": sha, "id": "old", "etags": {}}))
        self.up()
        self.assertIn("MANIFEST.json", self.store.objects)

    def test_smallest_files_for_a_rehearsal(self):
        self.up()
        r2.download(self.r, self.dir / "out", 3, smallest=2)
        self.assertEqual((self.dir / "out/sources.list").read_text().split(), ["local/D1.rfp", "t80/t80-2024-01-jan.rfp"])
        self.assertFalse((self.dir / "out/pool8.rfp").exists())

    def test_rehearsal_before_the_upload_is_complete(self):
        self.up()
        m = self.dir / "m.json"
        man = json.loads(self.store.objects.pop("MANIFEST.json")[0])
        self.store.objects.pop("t80/NOTICE.txt")
        man["files"] = {k: man["files"][k] for k in ("local/D1.rfp", "t80/t80-2024-01-jan.rfp")}
        m.write_text(json.dumps(man))
        r2.download(self.r, self.dir / "out", 3, smallest=2, manifest=m)
        self.assertEqual((self.dir / "out/sources.list").read_text().split(), list(man["files"]))
        for k in man["files"]:
            self.assertEqual((self.dir / "out" / k).read_bytes(), (self.data / k).read_bytes())

    def test_download_goes_on_and_repairs(self):
        self.up()
        out = self.dir / "out"
        out.mkdir()
        good = bytearray((self.data / "pool8.rfp").read_bytes())
        good[5500] ^= 1
        (out / "pool8.rfp.part").write_bytes(good)
        before = len(self.store.log)
        r2.download(self.r, out, 3)
        self.assertEqual(sum(m == "GET" and k == "pool8.rfp" for m, k, _ in self.store.log[before:]), 1)     # the damaged part only
        self.assertTrue(self.same(out))

    def test_there_and_back_in_processes(self):
        self.store.faults["500"] = 3
        self.up()
        self.store.faults.update({"damage": 2, "cut": 2, "500": 2})
        r2.download(self.r, self.dir / "out", 3, procs=4)
        self.assertTrue(self.same(self.dir / "out"))
        self.assertIn("Open Database License", (self.dir / "out/t80/NOTICE.txt").read_text())
        self.assertEqual((self.dir / "out/sources.list").read_text().split(), ["pool8.rfp", "local/D1.rfp", "t80/t80-2024-01-jan.rfp"])

    def test_parallel_download_goes_on_and_repairs(self):
        self.up()
        out = self.dir / "out"
        out.mkdir()
        good = bytearray((self.data / "pool8.rfp").read_bytes())
        good[5500] ^= 1
        (out / "pool8.rfp.part").write_bytes(good)
        before = len(self.store.log)
        r2.download(self.r, out, 3, procs=4)
        self.assertEqual(sum(m == "GET" and k == "pool8.rfp" for m, k, _ in self.store.log[before:]), 1)     # the damaged part only
        self.assertTrue(self.same(out))

    def test_held_out_sets_are_refused(self):
        rows = self.pin["ordered_sources"]
        val = self.data / "val-g1.bin"
        os.link(val, self.data / "local/innocent.rfp")
        (self.data / "local/copy.rfp").write_bytes(val.read_bytes())
        (self.data / "t80/t80-2024-03-mar.rfp").write_bytes(b"x")
        for name in ("val-g1.bin", "local/innocent.rfp", "local/copy.rfp", "t80/t80-2024-03-mar.rfp"):
            p = self.data / name
            bad = {"resolved": str(p), "bytes": p.stat().st_size, "mtime_ns": p.stat().st_mtime_ns}
            with self.subTest(name), self.assertRaisesRegex(SystemExit, "held-out"):
                self.files(ordered_sources=[*rows[:2], bad])
        with self.assertRaisesRegex(SystemExit, "expected"):
            self.files(ordered_sources=rows[:2])
        (self.data / "pool8.rfp").write_bytes(b"changed")
        with self.assertRaisesRegex(SystemExit, "not the file"):
            self.files()

    def test_rights(self):
        r2.check(self.w, self.r)
        self.assertEqual(self.store.objects, {})
        with self.assertRaisesRegex(r2.Fail, "CAN WRITE"):
            r2.check(self.w, self.w)

    def test_keys(self):
        f = self.dir / "r2.env"
        f.write_text("R2_ACCOUNT_ID=a\nR2_WRITE_KEY_ID=WID\nR2_WRITE_SECRET=wsecret\nR2_READ_KEY_ID='RID'\nR2_READ_SECRET=rsecret\n")
        f.chmod(0o600)
        run = lambda *a: subprocess.run([sys.executable, r2.__file__, *a, "--env-file", str(f)], capture_output=True, text=True)
        out = run("read-env").stdout
        self.assertIn("rsecret", out)
        self.assertNotIn("wsecret", out)
        self.assertNotIn("WRITE", out)
        r = run("download", "--out", str(self.dir / "o"))
        self.assertIn("holds the write key too", r.stderr)
        self.assertNotIn("secret", r.stderr)
        f.chmod(0o644)
        self.assertIn("chmod 600", run("check").stderr)

    def test_signature_against_curl(self):
        """curl signs the same request on its own; the server above accepts only our signature for it."""
        self.store.objects["a/b c.txt"] = (b"hello", "")
        sha = hashlib.sha256(b"").hexdigest()
        url = f"http://127.0.0.1:{self.store.at[1]}/{r2.BUCKET}/a/b%20c.txt"
        c = ["curl", "-sS", "--aws-sigv4", "aws:amz:auto:s3", "-H", f"x-amz-content-sha256: {sha}"]
        self.assertEqual(subprocess.run([*c, "--user", "RID:rsecret", url], capture_output=True).stdout, b"hello")
        self.assertEqual(subprocess.run([*c, "--user", "RID:wrong", url], capture_output=True).stdout, b"SignatureDoesNotMatch")

    def test_limiter(self):
        t = r2.time.monotonic()
        self.w.limiter = r2.Limiter(1e6)
        self.w.call("PUT", "x", body=bytes(700000))
        self.assertGreater(r2.time.monotonic() - t, 0.45)


if __name__ == "__main__":
    unittest.main()
