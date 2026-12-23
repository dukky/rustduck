#!/usr/bin/env python3
"""Builds the upload folder of the rented-GPU trial (scripts/vast_trial/README.md). Light work: reads headers and under 1 GB of data.

  python3 prepare.py --pin <a net run's pin.json> --init <one-bucket net> --trainer <nnue-trainer> --out ~/agent-runs/vast-trial/payload

The pin lists the training sources of the real nets. The sample takes the same share of 65K-position chunks from every
source, so it has the full data's mix. Nothing else is copied: no held-out set, no log, no path or host name.
"""
import argparse
import hashlib
import json
import random
import shutil
import struct
import subprocess
import tarfile
import zlib
from pathlib import Path

MAGIC, CHUNK, HEAD = b"RFPACK1\0", b"RFCK", 20      # docs/data-format.md: "RFCK" n:u32 bytes:u32 crc:u32 unit:u16 k:u8 0:u8
CHECK = 65536                                        # positions the losses are compared on
ROOT = Path(__file__).resolve().parents[2]
NOTICE = """Training data sample of the Rustduck chess engine (https://github.com/dukky/rustduck).

Contains positions from the Leela Chess Zero test80 training data (https://storage.lczero.org/files/training_data/),
made available under the Open Database License 1.0 (https://opendatacommons.org/licenses/odbl/1-0/); its contents are
under the Database Contents License 1.0. The other positions are Rustduck's own self-play. This sample is made
available under the same Open Database License.
"""


def header(f, at):
    f.seek(at)
    h = f.read(HEAD)
    if len(h) < HEAD or h[:4] != CHUNK:
        return None
    n, size, crc = struct.unpack("<3I", h[4:16])
    return (n, size, crc) if 0 < n < 1 << 20 and 0 < size < 1 << 26 else None


def chunk_at(f, at):
    """The first whole chunk that starts at or after byte `at` (checked by its CRC), or None at the end of the file."""
    f.seek(at)
    buf = f.read(1 << 24)
    i = buf.find(CHUNK)
    while i >= 0:
        h = header(f, at + i)
        if h:
            f.seek(at + i)
            raw = f.read(HEAD + h[1])
            if len(raw) == HEAD + h[1] and zlib.crc32(raw[HEAD:]) == h[2]:
                return at + i, raw, h[0]
        i = buf.find(CHUNK, i + 1)
    return None


def pick(paths, positions, total_positions, rng, taken):
    """Chunks for about `positions` positions, the same share of every source."""
    share, out = positions / total_positions, []
    for p in paths:
        with open(p, "rb") as f:
            if f.read(8) != MAGIC:
                raise SystemExit(f"{p} is not a packed file")
            size = p.stat().st_size
            sizes, at = [], 8
            while len(sizes) < 8 and (h := header(f, at)):
                sizes.append(HEAD + h[1])
                at += sizes[-1]
            want = size / (sum(sizes) / len(sizes)) * share
            k = int(want) + (rng.random() < want % 1)
            for j in range(k):
                got = chunk_at(f, 8 + int((j + rng.random()) / k * (size - 8)))
                if got and (p, got[0]) not in taken:
                    taken.add((p, got[0]))
                    out.append((got[1], got[2]))
    rng.shuffle(out)
    return out


def sources(pin):
    d = json.loads(Path(pin).read_text())
    held_out = {Path(v["resolved"]).resolve() for k, v in d["inputs"].items() if "val" in k}
    out = [Path(s["resolved"]).resolve() for s in d["ordered_sources"]]
    for p in out:
        if p in held_out or "val" in p.name.lower() or "mar" in p.name.lower():
            raise SystemExit(f"{p.name} looks like a held-out set")
    return out


def write(path, chunks):
    path.write_bytes(MAGIC + b"".join(c for c, _ in chunks))
    return sum(n for _, n in chunks)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("--pin", required=True)
    a.add_argument("--init", type=Path, required=True)
    a.add_argument("--trainer", required=True, help="a built nnue-trainer (CPU), used to unpack")
    a.add_argument("--out", type=Path, required=True)
    a.add_argument("--positions", type=float, default=25e6)
    a.add_argument("--speed-positions", type=float, default=100e6)
    a.add_argument("--total-positions", type=float, default=21.2e9, help="positions in all sources")
    a = a.parse_args()
    if a.out.exists():
        raise SystemExit(f"{a.out} exists; delete it first")
    a.out.mkdir(parents=True)
    rng, taken = random.Random(20261223), set()
    paths = sources(a.pin)
    n = write(a.out / "sample.rfp", pick(paths, a.positions, a.total_positions, rng, taken))
    # The losses are compared on other chunks of the same training sources, so no held-out set leaves the house.
    write(a.out / "check.rfp", pick(paths, 6e6, a.total_positions, rng, taken))
    subprocess.run([a.trainer, "unpack", str(a.out / "check.rfp"), str(a.out / "check.tmp")], check=True)
    raw = (a.out / "check.tmp").read_bytes()
    step = len(raw) // 32 // CHECK
    (a.out / "check.bin").write_bytes(b"".join(raw[32 * i:32 * i + 32] for i in range(0, step * CHECK, step)))
    (a.out / "check.rfp").unlink()
    (a.out / "check.tmp").unlink()
    shutil.copyfile(a.init, a.out / "init.bin")
    # For the speeds: more positions than the 67M shuffle buffer and more bytes than a server's cache. Its own random draw,
    # so the files above stay the same.
    big = write(a.out / "speed.rfp", pick(paths, a.speed_positions, a.total_positions, random.Random(20261224), set()))
    (a.out / "NOTICE.txt").write_text(NOTICE)
    subprocess.run(["git", "-C", str(ROOT), "archive", "--format=tar", "-o", str(a.out.resolve() / "src.tar"), "HEAD",
                    "tools/nnue-trainer", "tools/nnue-trainer-cuda", "LICENSE", "scripts/vast_trial/remote.sh", "scripts/vast_trial/bullet-bench"], check=True)
    with tarfile.open(a.out / "src.tar") as t:
        names = t.getnames()
    files = sorted(p for p in a.out.iterdir())
    man = {"positions": n, "speed_positions": big, "check_positions": CHECK, "files": {p.name: {"bytes": p.stat().st_size, "sha256": sha(p)} for p in files},
           "source_files": names}
    (a.out / "MANIFEST.json").write_text(json.dumps(man, indent=1) + "\n")
    print(f"{n / 1e6:.1f}M sample positions, {big / 1e6:.1f}M for the speeds, {CHECK} check positions")
    for p in files:
        print(f"{p.stat().st_size / 1e6:9.1f} MB  {p.name}")


if __name__ == "__main__":
    main()
